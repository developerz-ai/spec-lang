import { afterAll, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { drawn, heard, madeTwice, parseKills, Shell } from "./kills.ts";

describe("kills.txt", () => {
  it("has calls and questions, each as a shell and as a test says it", () => {
    expect(
      parseKills(
        '# what\nrounds 9\ndue ^1: \noutside LOG\nattempts m.t 2\nserve ["serve","-p"]\ncall ["add","a b"] add("a b")\nrequest ["POST","/a","{\\"b\\":1}"] a(1)\nask ["list"] list()\n',
      ),
    ).toEqual({
      rounds: 9,
      due: /^1: /,
      outside: "LOG",
      attempts: new Map([["m.t", 2]]),
      serve: ["serve", "-p"],
      calls: [
        { args: ["add", "a b"], says: 'add("a b")' },
        { args: ["POST", "/a", '{"b":1}'], says: "a(1)", isRequest: true },
      ],
      asks: [{ args: ["list"], says: "list()" }],
    });
    for (const line of ["call add add()", 'say ["a"] a()', 'call ["a"]', "rounds many", "due", 'request ["GET","/a",""] a()'])
      expect(() => parseKills(`${line}\n`)).toThrow("kills.txt:1");
    expect(() => parseKills('rounds 9\ncall ["a"] a()\n')).toThrow("an `ask`");
  });
});

describe("what waited", () => {
  const fell = ["1: tea", "2: eggs", "3: bread"];
  it("is said in order, each line at least once", () => {
    expect(heard(fell, fell, 0)).toBeUndefined();
    expect(heard(["1: tea", "3: bread"], fell, 9)).toBe('"3: bread" comes before "2: eggs"');
    expect(heard(["1: tea", "2: eggs"], fell, 9)).toBe('"3: bread" is not said');
    expect(heard([], [], 0)).toBeUndefined();
  });
  it("is said again only after a kill, from where it began", () => {
    const twice = ["1: tea", "2: eggs", "1: tea", "2: eggs", "3: bread"];
    expect(heard(twice, fell, 1)).toBeUndefined();
    expect(heard(twice, fell, 0)).toBe("lines are said again 1 times after 0 kills");
    expect(heard(["2: eggs", ...fell], fell, 1)).toBe('"2: eggs" comes before "1: tea"');
  });
});

it("what the outside is asked twice needs a kill in between, or a second attempt", () => {
  const twice = (...lines: string[]) => madeTwice(lines, new Map([["m.again", 2]]));
  expect(twice("ask a m.t/1", "end a m.t/1", "ask a m.t/2", "")).toBeUndefined();
  expect(twice("ask a m.t/1", "ask a m.t/2", "ask a m.t/1")).toBe("ask a m.t/1");
  expect(twice("ask a m.t/1", "kill", "ask a m.t/1", "ask a m.t/1", "dead", "ask a m.t/1")).toBeUndefined();
  expect(twice("kill", "dead", "ask a m.t/1", "ask a m.t/1")).toBe("ask a m.t/1");
  expect(twice("ask a m.again/1", "ask a m.again/1")).toBeUndefined();
  expect(twice("ask a m.again/1", "ask a m.again/1", "ask a m.again/1")).toBe("ask a m.again/1");
});

it("a seed decides what is drawn", () => {
  const of = (seed: number) => Array.from({ length: 200 }, drawn(seed).bind(undefined, 10));
  expect(of(1)).toEqual(of(1));
  expect(of(1)).not.toEqual(of(2));
  expect(new Set(of(3)).size).toBe(10);
});

describe("`serve` that is asked to stop", () => {
  const dir = mkdtempSync(join(tmpdir(), "corpus-serve-"));
  afterAll(() => rmSync(dir, { recursive: true }));
  /** An app whose `serve` is what is written here. */
  const shellOf = (name: string, serve: string) => {
    const app = join(dir, name);
    const flock = JSON.stringify(join(import.meta.dir, "../lib/flock.ts"));
    writeFileSync(app, `#!/usr/bin/env bun\nimport { takeFile } from ${flock};\n${serve}\n`, { mode: 0o755 });
    return new Shell([app], { bin: "app", store: "s.json" }, () => 0);
  };
  const LISTENS = 'process.on("SIGTERM", () => process.exit(0));';
  // The judge asks for the lock too, so the app may have to ask twice, as a printed one does.
  const STAYS = 'while (!takeFile("s.json.out.lock")) await Bun.sleep(1);\nsetInterval(() => {}, 1000);';

  it("is asked once it has its place, however long it takes to start", async () => {
    const shell = shellOf("slow", `await Bun.sleep(300);\n${LISTENS}\n${STAYS}`);
    try {
      await shell.serve();
      expect(await shell.end("SIGTERM")).toBeNull();
      await shell.serve();
      expect(await shell.stands()).toBe(true);
      expect(await shell.end("SIGTERM")).toBe(0);
    } finally {
      await shell.close();
    }
  });
  it("has no place when it ended, or never took one", async () => {
    const [ended, idle] = [shellOf("ended", "process.exit(3);"), shellOf("idle", "setInterval(() => {}, 1000);")];
    try {
      await Promise.all([ended.serve(), idle.serve()]);
      expect(await ended.stands()).toBe(false);
      expect(await idle.stands(200)).toBe(false);
    } finally {
      await Promise.all([ended.close(), idle.close()]);
    }
  });
});
