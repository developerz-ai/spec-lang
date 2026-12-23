// The threads: which question goes when, and what a new program does to the ones before it.

import { describe, expect, test } from "bun:test";
import { Checker, FIRST_TRACES, type Listener } from "../src/engine/checker.ts";
import { Pool, type Program, Stopped, type Thread } from "../src/engine/pool.ts";
import type { Opened, Ran, Source, Unit } from "../src/engine/protocol.ts";
import { type Answer, type Ask, serve, type ToWorker } from "../src/engine/worker.ts";
import { wasm } from "./wasm.ts";

/** A worker the test answers for. */
class FakeThread implements Thread {
  onmessage: Thread["onmessage"] = null;
  asked: { id: number; program: number; ask: Ask }[] = [];
  ended = false;
  postMessage(message: ToWorker): void {
    if ("job" in message) this.asked.push(message.job);
  }
  terminate(): void {
    this.ended = true;
  }
  /** Answer the question it has. */
  answer(answer: unknown): void {
    this.onmessage?.({ data: { id: this.asked.at(-1)?.id ?? 0, answer } });
  }
  stop(): void {
    this.onmessage?.({ data: { id: this.asked.at(-1)?.id ?? 0, stopped: "out of stack" } });
  }
}

function fakes(size: number): { threads: FakeThread[]; pool: Pool } {
  const threads: FakeThread[] = [];
  const spawn = () => {
    const thread = new FakeThread();
    threads.push(thread);
    return thread;
  };
  return { threads, pool: new Pool(spawn, size) };
}

const program = (number: number): Program => ({ number, files: [] });
const settle = () => Bun.sleep(0);

describe("the pool", () => {
  test("gives each worker one question at a time, in order", async () => {
    const { threads, pool } = fakes(2);
    const answers = [0, 1, 2].map((unit) => pool.ask(program(1), { do: "run", unit, traces: 0 }));
    expect(threads.map((t) => t.asked.length)).toEqual([1, 1, 0]);
    threads[1]?.answer("b");
    expect(threads.map((t) => t.asked.length)).toEqual([1, 2, 0]);
    threads[1]?.answer("c");
    threads[0]?.answer("a");
    expect(await Promise.all(answers)).toEqual(["a", "b", "c"]);
  });

  test("drops what is queued and puts the spare worker in for the busy one", async () => {
    const { threads, pool } = fakes(1);
    const running = pool.ask(program(1), { do: "open" });
    const queued = pool.ask(program(1), { do: "breaks" });
    pool.cancel();
    expect(await Promise.all([running, queued])).toEqual([undefined, undefined]);
    expect(threads.map((t) => t.ended)).toEqual([true, false, false]);
    // The old worker's answer comes too late to be taken for the new question's.
    const next = pool.ask(program(2), { do: "open" });
    threads[0]?.answer("old");
    threads[1]?.answer("new");
    expect(await next).toBe("new");
  });

  test("leaves idle workers alone", async () => {
    const { threads, pool } = fakes(2);
    const asked = pool.ask(program(1), { do: "open" });
    threads[0]?.answer(1);
    await asked;
    pool.cancel();
    expect(threads.length).toBe(3);
  });

  test("replaces a worker that trapped, and goes on with the queue", async () => {
    const { threads, pool } = fakes(1);
    const bad = pool.ask(program(1), { do: "open" });
    const good = pool.ask(program(1), { do: "breaks" });
    threads[0]?.stop();
    expect(bad).rejects.toBeInstanceOf(Stopped);
    threads[1]?.answer([]);
    expect(await good).toEqual([]);
    expect(threads[0]?.ended).toBe(true);
  });
});

const unit = (name: string, kind: Unit["kind"]): Unit => ({ decl: `m.${name}`, name, kind, place: { file: "m.slg", from: 0, to: 0 } });
const ran = (status: "pass" | "fail"): Ran => ({ checks: [{ kind: "law", decl: "m.x", label: "", status, evidence: "" }] });

function listener(heard: string[]): Listener {
  return {
    opened: (o) => heard.push(`opened ${o.stage}`),
    judged: (i, r, final) => heard.push(`${i} ${r.checks[0]?.status} ${final ? "final" : "so far"}`),
    finished: () => heard.push("finished"),
    stopped: () => heard.push("stopped"),
  };
}

describe("the checker", () => {
  test("asks tests first, then laws on a few traces, then the laws that held on all of them", async () => {
    const { threads, pool } = fakes(1);
    const [thread] = threads;
    const heard: string[] = [];
    const done = new Checker(pool).check([], listener(heard));
    const opened: Opened = { stage: "ready", diagnostics: [], units: [unit("holds", "law"), unit("breaks", "law"), unit("t", "test")] };
    for (const answer of [opened, ran("pass"), ran("pass"), ran("fail"), ran("pass")]) {
      thread?.answer(answer);
      await settle();
    }
    await done;
    const asked = thread?.asked.slice(1).map(({ ask }) => (ask.do === "run" ? [ask.unit, ask.traces] : ask.do));
    expect(asked).toEqual([
      [2, 0],
      [0, FIRST_TRACES],
      [1, FIRST_TRACES],
      [0, 0],
    ]);
    expect(heard).toEqual(["opened ready", "2 pass final", "0 pass so far", "1 fail final", "0 pass final", "finished"]);
  });

  test("says nothing more of a program once a newer one came", async () => {
    const { threads, pool } = fakes(1);
    const checker = new Checker(pool);
    const [first, second]: [string[], string[]] = [[], []];
    const old = checker.check([], listener(first));
    const now = checker.check([], listener(second));
    threads[0]?.answer({ stage: "ready", diagnostics: [], units: [] });
    threads[1]?.answer({ stage: "parse", diagnostics: [], units: [] });
    await Promise.all([old, now]);
    expect(first).toEqual([]);
    expect(second).toEqual(["opened parse", "finished"]);
  });

  test("says when the interpreter stopped", async () => {
    const { threads, pool } = fakes(1);
    const heard: string[] = [];
    const done = new Checker(pool).check([], listener(heard));
    threads[0]?.stop();
    await done;
    expect(heard).toEqual(["stopped"]);
  });
});

describe("a worker", () => {
  const files = (text: string): Source[] => [{ path: "m.slg", text }];
  const job = (id: number, number: number, text: string, ask: Ask): ToWorker => ({ job: { id, program: number, files: files(text), ask } });

  test("opens a program before the first question about it", async () => {
    const answers: Answer[] = [];
    const receive = serve((a) => answers.push(a));
    await receive({ boot: await wasm() });
    await receive(job(1, 1, "test a = { assert 1 == 1; }", { do: "run", unit: 0, traces: 0 }));
    await receive(job(2, 2, "test a = { assert 1 == 2; }", { do: "run", unit: 0, traces: 0 }));
    const statuses = answers.map((a) => ("answer" in a ? (a.answer as Ran).checks[0]?.status : a.stopped));
    expect(statuses).toEqual(["pass", "fail"]);
  });

  test("a recursion that does not end is a failed check, not a lost worker", async () => {
    const answers: Answer[] = [];
    const receive = serve((a) => answers.push(a));
    await receive({ boot: await wasm() });
    await receive(job(1, 1, "fn f(n: Int) -> Int = f(n + 1);\ntest a = { assert f(0) == 1; }", { do: "run", unit: 0, traces: 0 }));
    const [first] = answers;
    if (!first || !("answer" in first)) throw new Error(JSON.stringify(first));
    expect((first.answer as Ran).checks[0]?.diagnostic?.code).toBe("E-RUNTIME");
  });
});
