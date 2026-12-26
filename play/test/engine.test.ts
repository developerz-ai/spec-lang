// The threads: which question goes when, and what a new program does to the ones before it.

import { afterAll, describe, expect, test } from "bun:test";
import { Breaks } from "../src/engine/breaks.ts";
import { Checker, FIRST_TRACES, type Listener } from "../src/engine/checker.ts";
import { type Maybe, Pool, type Program, Stopped, type Thread } from "../src/engine/pool.ts";
import type { Break, Fix, Opened, Ran, Source, Tried, Unit } from "../src/engine/protocol.ts";
import { type Answer, type Ask, serve, type ToWorker } from "../src/engine/worker.ts";
import { LESSONS } from "../src/page/lessons.ts";
import { wasm } from "./wasm.ts";

const SLOW = 120_000;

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
/** What was to happen at once has happened, timers without a time too. */
const settle = () => new Promise<void>((done) => setTimeout(done));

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
const mend: Fix = { does: "`>=` for `>`", edits: [] };
const ran = (status: "pass" | "fail"): Ran => ({ checks: [{ kind: "law", decl: "m.x", label: "", status, evidence: "" }] });

function listener(heard: string[]): Listener {
  return {
    opened: (o) => heard.push(`opened ${o.stage}`),
    judged: (i, r, final) => heard.push(`${i} ${r.checks[0]?.status} ${final ? "final" : "so far"}`),
    finished: () => heard.push("finished"),
    mended: (i, mends) => heard.push(`${i} mended by ${mends.map((m) => m.does)}`),
    stopped: () => heard.push("stopped"),
  };
}

describe("the checker", () => {
  test("asks tests first, then laws on a few traces, then the laws that held on all of them, then what mends the others", async () => {
    const { threads, pool } = fakes(1);
    const [thread] = threads;
    const heard: string[] = [];
    const done = new Checker(pool).check([], listener(heard));
    const opened: Opened = { stage: "ready", diagnostics: [], units: [unit("holds", "law"), unit("breaks", "law"), unit("t", "test")] };
    for (const answer of [opened, ran("pass"), ran("pass"), ran("fail"), ran("pass"), [mend]]) {
      thread?.answer(answer);
      await settle();
    }
    await done;
    const asked = thread?.asked.slice(1).map(({ ask }) => (ask.do === "run" ? [ask.unit, ask.traces] : ask.do));
    expect(asked).toEqual([[2, 0], [0, FIRST_TRACES], [1, FIRST_TRACES], [0, 0], "mends"]);
    const known = ["opened ready", "2 pass final", "0 pass so far", "1 fail final", "0 pass final", "finished"];
    expect(heard).toEqual([...known, "1 mended by `>=` for `>`"]);
  });

  test("a key that comes while mends are looked for ends the search, and waits for one check alone", async () => {
    const { threads, pool } = fakes(1);
    const checker = new Checker(pool);
    const opened: Opened = { stage: "ready", diagnostics: [], units: [unit("a", "law"), unit("b", "law")] };
    const one = [opened, ran("fail"), ran("fail")];
    const [first, second]: [string[], string[]] = [[], []];
    const tell = async (thread: number, answers: unknown[]) => {
      for (const answer of answers) {
        threads[thread]?.answer(answer);
        await settle();
      }
    };
    const old = checker.check([], listener(first));
    await tell(0, one);
    expect(threads[0]?.asked.at(-1)?.ask).toEqual({ do: "mends", unit: 0 });
    void checker.check([], listener(second));
    expect(threads[0]?.ended).toBe(true);
    await tell(1, one);
    await old;
    // As many answers as a check has questions, and it is over: nothing of the search came between them.
    expect(second).toEqual(first);
    expect(second.at(-1)).toBe("finished");
    expect(threads[1]?.asked.map(({ program, ask }) => [program, ask.do])).toEqual([
      [2, "open"],
      [2, "run"],
      [2, "run"],
      [2, "mends"],
    ]);
  });

  test("an interpreter that stops while it looks for mends takes nothing back, and the next is looked for", async () => {
    const { threads, pool } = fakes(1);
    const heard: string[] = [];
    const done = new Checker(pool).check([], listener(heard));
    for (const answer of [{ stage: "ready", diagnostics: [], units: [unit("a", "test"), unit("b", "test")] }, ran("fail"), ran("fail")]) {
      threads[0]?.answer(answer);
      await settle();
    }
    threads[0]?.stop();
    await settle();
    threads[1]?.answer([mend]);
    await done;
    expect(heard).toEqual(["opened ready", "0 fail final", "1 fail final", "finished", "1 mended by `>=` for `>`"]);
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

const wrong = (n: number): Break => ({ decl: "m.f", does: `edit ${n}`, edits: [] });

describe("the wrong edits", () => {
  /** As many as there are answers, in the order 2, 0, 3, 1, and which of them were tried. */
  function drawn(answers: Maybe<Tried>[]) {
    const tried: number[] = [];
    const lots = [0.2, 0.4, 0.1, 0.3];
    const answer = async (n: number) => {
      tried.push(n);
      return answers[n];
    };
    const edits = new Breaks(
      answers.map((_, n) => wrong(n)),
      answer,
      () => lots.shift() ?? 1,
    );
    return { edits, tried };
  }

  test("are tried in the order that was drawn, up to the first that a check catches", async () => {
    const { edits, tried } = drawn(["unseen", "caught", "refused", "caught"]);
    expect(await edits.next()).toEqual(wrong(3));
    expect(tried).toEqual([2, 0, 3]);
    // The next press goes on from there, and comes round to those alone that a check catches.
    expect([await edits.next(), await edits.next(), await edits.next()]).toEqual([wrong(1), wrong(3), wrong(1)]);
    expect(tried).toEqual([2, 0, 3, 1, 3, 1]);
    expect(edits.unseen).toBe(1);
  });

  test("give the one that a button names before the others", async () => {
    const { edits, tried } = drawn(["caught", "caught", "caught", "caught"]);
    expect(await edits.next("edit 1")).toEqual(wrong(1));
    expect(await edits.next()).toEqual(wrong(2));
    expect(tried).toEqual([1, 2]);
    // Wherever the draw has put it.
    for (const n of [0, 1, 2, 3]) expect(await drawn(["caught", "caught", "caught", "caught"]).edits.next(`edit ${n}`)).toEqual(wrong(n));
  });

  test("say that no check sees any, and nothing when a newer program came", async () => {
    const { edits, tried } = drawn(["unseen", "refused", "unseen", "unseen"]);
    expect([await edits.next(), edits.unseen, tried.length]).toEqual([null, 3, 4]);
    expect(await drawn([undefined]).edits.next()).toBeUndefined();
  });
});

describe("with one worker, what a person asks for", () => {
  const opened: Opened = { stage: "ready", diagnostics: [], units: [unit("a", "law"), unit("b", "law")] };
  const questions: [string, (checker: Checker) => Promise<unknown>, Ask][] = [
    ["Break it for me", (checker) => checker.breaks(), { do: "breaks" }],
    ["a step through a test", (checker) => checker.replay(1), { do: "replay", unit: 1 }],
  ];
  const running: [string, unknown[], Ask[]][] = [
    [
      "a check",
      [opened],
      [
        { do: "run", unit: 0, traces: FIRST_TRACES },
        { do: "run", unit: 1, traces: FIRST_TRACES },
      ],
    ],
    ["the search for mends", [opened, ran("fail"), ran("fail")], [{ do: "mends", unit: 0 }]],
  ];
  const asks = (thread?: FakeThread) => thread?.asked.map(({ ask }) => ask);

  /** A checker whose one worker has given these answers and is busy with the next question. */
  async function busy(answers: unknown[]) {
    const { threads, pool } = fakes(1);
    const checker = new Checker(pool);
    const heard: string[] = [];
    void checker.check([], listener(heard));
    for (const answer of answers) {
      threads[0]?.answer(answer);
      await settle();
    }
    return { threads, checker, heard };
  }

  for (const [what, answers, next] of running) {
    test.each(questions)(`ends ${what}, which begins again after the answer: %s`, async (_, question, ask) => {
      const { threads, checker, heard } = await busy(answers);
      expect(asks(threads[0])?.at(-1)).toEqual(next[0] as Ask);
      const known = [...heard];
      const answer = question(checker);
      expect(threads[0]?.ended).toBe(true);
      expect(asks(threads[1])).toEqual([ask]);
      threads[1]?.answer([]);
      expect(await answer).toBeDefined();
      for (const _ of next) {
        await settle();
        threads[1]?.answer(what === "a check" ? ran("fail") : [mend]);
      }
      await settle();
      expect(asks(threads[1])?.slice(0, 1 + next.length)).toEqual([ask, ...next]);
      // Nobody hears that it was ended, and it says what it would have said.
      expect(heard.slice(known.length)[0]).toBe(what === "a check" ? "0 fail final" : "0 mended by `>=` for `>`");
    });
  }

  test("leads to a new program, whose check finds the worker free, and nothing of the page comes between", async () => {
    const { threads, checker } = await busy([opened]);
    const press = async () => {
      expect(await (await checker.breaks())?.next()).toBeDefined();
      void checker.check([], listener([]));
    };
    const pressed = press();
    for (const answer of [[wrong(0), wrong(1), wrong(2)], "unseen", "caught"]) {
      threads[1]?.answer(answer);
      await settle();
    }
    await pressed;
    expect(threads[1]?.ended).toBe(false);
    // The third edit is not tried: the second is the answer.
    expect(asks(threads[1])?.map((ask) => ask.do)).toEqual(["breaks", "try", "try", "open"]);
  });

  test("waits for what was asked before it, and ends nothing where a worker is free", async () => {
    const { threads, checker } = await busy([opened, ran("fail"), ran("fail")]);
    const both: Promise<unknown>[] = [checker.replay(0), checker.replay(1)];
    threads[1]?.answer("one");
    await settle();
    threads[1]?.answer("two");
    expect(await Promise.all(both)).toEqual(["one", "two"]);
    expect(threads[1]?.ended).toBe(false);

    const two = fakes(2);
    void two.pool.ask(program(1), { do: "breaks" });
    void two.pool.askFirst(program(1), { do: "breaks" });
    expect(two.threads.map((t) => [t.asked.length, t.ended])).toEqual([
      [1, false],
      [1, false],
      [0, false],
    ]);
  });
});

describe("real workers", () => {
  const threads: Worker[] = [];
  afterAll(() => {
    for (const thread of threads) thread.terminate();
  });

  // Two laws that a missing guard breaks: the search for what mends the one ends and that for the other would begin.
  const LAW = "law no_stamp_is_lost";
  const RED = (LESSONS.find((l) => l.id === "lesson-9")?.files ?? []).map(({ path, text }) => ({
    path,
    text: `${text}\n${text.slice(text.indexOf(LAW), text.indexOf("@given")).replace(LAW, "law nor_the_second_time")}`,
  }));

  /** The milliseconds from a check to where all of its units are known, and to where the search for mends is over. */
  function timed(checker: Checker): { known: Promise<number>; over: Promise<number> } {
    const known = Promise.withResolvers<number>();
    const start = performance.now();
    const over = checker.check(RED, {
      opened: (opened) => expect(opened.units.filter((u) => u.kind === "law").length).toBe(2),
      judged: () => {},
      finished: () => known.resolve(performance.now() - start),
      mended: () => {},
      stopped: (message) => known.reject(new Error(message)),
    });
    return { known: known.promise, over: over.then(() => performance.now() - start) };
  }

  test(
    "with one of them, a key after a red run is answered in about the time of one check",
    async () => {
      const boot = await wasm();
      const spawn = () => {
        const thread = new Worker(new URL("../src/engine/worker-entry.ts", import.meta.url).href);
        thread.postMessage({ boot });
        threads.push(thread);
        return thread as unknown as Thread;
      };
      const checker = new Checker(new Pool(spawn, 1));
      const first = timed(checker);
      const one = await first.known;
      await first.over;
      const warm = timed(checker);
      const search = ((await warm.over) - (await warm.known)) / 2;
      // Each key comes when the search of the one before has begun. The machine does other things too: the best of three.
      await timed(checker).known;
      const next = [await timed(checker).known, await timed(checker).known, await timed(checker).known];
      expect(Math.min(...next)).toBeLessThan(one + search / 2);
    },
    SLOW,
  );
});

describe("a worker", () => {
  const files = (text: string): Source[] => [{ path: "m.slg", text }];
  const job = (id: number, number: number, text: string, ask: Ask): ToWorker => ({ job: { id, program: number, files: files(text), ask } });

  test("opens a program before the first question about it", async () => {
    const answers: Answer[] = [];
    const receive = serve((a) => answers.push(a));
    await receive({ boot: await wasm() });
    await receive(job(1, 1, "test a = { assert 1 + 1 == 2; }", { do: "run", unit: 0, traces: 0 }));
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
