import { afterAll, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { askedAgain, drawn, heard, parseKills, Shell, worldOf } from "./kills.ts";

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

describe("what the outside is asked again", () => {
  const again = (...lines: string[]) => askedAgain(lines, new Map([["m.again", 2]]));
  it("needs a kill in between, or a second attempt", () => {
    expect(again("ask a m.t/1 x", "end a m.t/1", "ask a m.t/2 x", "")).toBeUndefined();
    expect(again("ask a m.t/1 x", "ask a m.t/2 x", "ask a m.t/1 x")).toBe("asked twice, and nobody was killed: ask a m.t/1 x");
    expect(again("ask a m.t/1 x", "kill", "ask a m.t/1 x", "ask a m.t/1 x", "dead", "ask a m.t/1 x")).toBeUndefined();
    expect(again("kill", "dead", "ask a m.t/1 x", "ask a m.t/1 x")).toBe("asked twice, and nobody was killed: ask a m.t/1 x");
    expect(again("ask a m.again/1 x", "ask a m.again/1 y")).toBeUndefined();
    expect(again("ask a m.again/1 x", "ask a m.again/1 x", "ask a m.again/1 x")).toContain("asked twice");
  });
  it("was out in the file when somebody was killed", () => {
    const asked = ["ask a m.t/1 x", "ask a m.t/2 x", "kill", "dead"];
    expect(again(...asked, "out m.t/2", "ask a m.t/2 x")).toBeUndefined();
    expect(again(...asked, "out m.t/2", "ask a m.t/1 x")).toBe("asked again, and its reply was in the file: ask a m.t/1 x");
    expect(again(...asked, "out ", "ask a m.t/2 x")).toBe("asked again, and its reply was in the file: ask a m.t/2 x");
    // A later kill does not excuse it either, and what was asked first when the file was read may not be in it.
    expect(again(...asked, "out m.t/2", "kill", "dead", "out m.t/1 m.t/2", "ask a m.t/1 x")).toContain("its reply was in the file");
    expect(again(...asked, "ask a m.t/3 x", "out m.t/1 m.t/2", "kill", "dead", "out m.t/3", "ask a m.t/3 x")).toBeUndefined();
    expect(again("ask a m.again/1 x", "kill", "dead", "out ", "ask a m.again/1 y")).toBeUndefined();
  });
  it("is asked with the same arguments", () => {
    expect(again("ask a m.t/1 5 x", "kill", "dead", "out m.t/1", "ask a m.t/1 6 x")).toBe(
      "asked again with something else: ask a m.t/1 5 x, then ask a m.t/1 6 x",
    );
  });
});

describe("the world an app is in", () => {
  const dir = mkdtempSync(join(tmpdir(), "corpus-world-"));
  afterAll(() => rmSync(dir, { recursive: true }));
  const kills = parseKills('rounds 1\ncall ["add"] add()\nask ["list"] list()\n');
  const engine = [{ asks: [["1"]], fell: [], done: true }];
  /** What is wrong with an app that begins with this in its file, and is this program. */
  const wrongOf = async (name: string, calls: unknown[], program: string, most: { ms: number; looks: number }) => {
    const app = join(dir, name);
    const file =
      'const file = JSON.parse(readFileSync("s.json", "utf8"));\nconst put = () => writeFileSync("s.json", JSON.stringify(file));';
    writeFileSync(app, `#!/usr/bin/env bun\nimport { readFileSync, writeFileSync } from "node:fs";\n${file}\n${program}\n`, {
      mode: 0o755,
    });
    const shell = new Shell([app], { bin: "app", store: "s.json" }, () => 0);
    try {
      writeFileSync(shell.store, JSON.stringify({ words: 0, kernel: { calls } }));
      const is = await worldOf(kills, shell, engine, most);
      return typeof is === "string" ? is : undefined;
    } finally {
      await shell.close();
    }
  };
  const OUT = [{ run: ["m.t", 0], step: [1] }];
  const PATIENT = { ms: 60_000, looks: 1_000 };

  it("may come after an answer, however long that one took", async () => {
    const finishes =
      "console.log(file.words);\nif (file.kernel.calls.length > 0) { await Bun.sleep(50); file.words = 1; file.kernel.calls = []; put(); }";
    expect(await wrongOf("finishes", OUT, finishes, { ms: 1, looks: 1_000 })).toBeUndefined();
  });
  it("is another when nothing is out and it says the same again", async () => {
    expect(await wrongOf("wrong", [], "console.log(file.words);", PATIENT)).toBe('the app says [["0"]]');
    expect(await wrongOf("fails", [], 'console.log(1);\nconsole.error("lost");\nprocess.exit(3);', PATIENT)).toBe(
      '["list"] ends with 3: lost\n',
    );
  });
  it("is none when a kill has left half a file: the app is wrong, and the judge goes on", async () => {
    const app = join(dir, "half");
    writeFileSync(
      app,
      '#!/usr/bin/env bun\nawait Bun.write("s.json", `{"kernel":{"calls":[`);\nconsole.error("no store");\nprocess.exit(1);\n',
      {
        mode: 0o755,
      },
    );
    const shell = new Shell([app], { bin: "app", store: "s.json" }, () => 0);
    try {
      expect(await worldOf(kills, shell, engine, PATIENT)).toBe('["list"] ends with 1: no store\n');
      shell.died();
      expect(shell.calls()).toEqual([]);
    } finally {
      await shell.close();
    }
  });
  it("is not known while a call is out, or while its file changes", async () => {
    expect(await wrongOf("waits", OUT, "console.log(file.words);", { ms: 50, looks: 1_000 })).toBe(
      'no answer within 0.05 s: 1 calls are out, and the app says [["0"]]',
    );
    const goesOn = "console.log(0);\nfile.words += 1;\nput();";
    expect(await wrongOf("goes-on", [], goesOn, { ms: 60_000, looks: 3 })).toBe("no rest: the file of the app has changed at 3 looks");
  });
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
  it("is killed when it goes on, and no kill of the judge excuses a call that does", async () => {
    const shell = shellOf("endless", 'process.on("SIGTERM", () => {});\nsetInterval(() => {}, 1000);');
    try {
      const late = { code: 124, err: "it goes on for 0.3 s" };
      expect(await shell.call([], undefined, [], 300)).toMatchObject(late);
      expect(await shell.call([], "asked", [], 300)).toMatchObject(late);
      expect(await shell.call([], 50, [], 5000)).toMatchObject({ code: null });
      await shell.serve();
      await Bun.sleep(300);
      expect(await shell.end("SIGTERM", 300)).toBeNull();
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
