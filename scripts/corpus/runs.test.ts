import { describe, expect, it } from "bun:test";
import { appendFileSync, chmodSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Pool } from "./pool.ts";
import { holdsForm, parseRuns, playAll } from "./runs.ts";

const HEAD = "bin shop\nstore .shop.json\napp ts ShopTs\n";
const parse = (text: string) => parseRuns(HEAD + text, ["ts"]);

describe("runs.txt", () => {
  it("names the executable, its store and each target's app, then plays cases", () => {
    const runs = parse(
      '# case: one\n& SHOP_STORE=a=b\n< {}\n$ ["add","a b"]\n> 1\n>j "a\\tb"\n! no\n? 3\n= absent\n# a comment\n\n$ ["list"]\n',
    );
    expect(runs).toEqual({
      bin: "shop",
      store: ".shop.json",
      apps: new Map([["ts", "ShopTs"]]),
      refused: new Map(),
      cases: [
        {
          name: "one",
          steps: [
            { kind: "env", name: "SHOP_STORE", value: "a=b" },
            { kind: "seed", text: "{}\n" },
            { kind: "call", args: ["add", "a b"], out: "1\na\tb\n", err: "no\n", log: "", code: 3 },
            { kind: "store", text: null },
            { kind: "call", args: ["list"], out: "", err: "", log: "", code: 0 },
          ],
        },
      ],
    });
  });

  it("names the code with which an app is refused, and sets the time", () => {
    const runs = parseRuns(`${HEAD}app ruby ShopRuby E-UNSUPPORTED\n# case: one\n@ 1500\n`, ["ts", "ruby"]);
    expect([...runs.apps.keys()]).toEqual(["ts", "ruby"]);
    expect(runs.refused).toEqual(new Map([["ruby", "E-UNSUPPORTED"]]));
    expect(runs.cases[0]?.steps).toEqual([{ kind: "clock", ms: "1500" }]);
  });

  it("refuses a line that is none, and a file that leaves something out", () => {
    for (const line of ["> before a call", '$ "add"', "$ add", "? x", "+ x", '>j "', "& no value", "@ noon"])
      expect(() => parse(`# case: one\n${line}\n`)).toThrow("runs.txt:5");
    expect(() => parse('# case: one\n$ ["a"]\n= x\n> late\n')).toThrow("runs.txt:7");
    for (const line of ["app go ShopGo", "app ts Twice", "bin", "bin other", "name shop"])
      expect(() => parse(`${line}\n`)).toThrow("runs.txt:4");
    expect(() => parse("")).toThrow("a case");
    expect(() => parseRuns(`${HEAD}# case: one\n`, ["ts", "ruby"])).toThrow("ruby too");
  });
});

describe("the form of a store", () => {
  const holds = (text: string, part?: string) => holdsForm(parse(`# case: one\n${text}`).cases, part);

  it("is held where a call makes another of one that was there", () => {
    expect(holds('< {"a":1}\n$ ["add"]\n= {"a":2}\n')).toBe(true);
    // Nothing was there, nothing is asked, or nothing was written.
    for (const text of ['$ ["add"]\n= {"a":2}\n', '< {"a":1}\n$ ["add"]\n', '< {"a":1}\n$ ["list"]\n= {"a":1}\n', "< {}\n= absent\n"])
      expect(holds(text)).toBe(false);
    // In another case.
    expect(holds('< {"a":1}\n# case: two\n$ ["add"]\n= {"a":2}\n')).toBe(false);
  });

  it("is held of a part when both stores have it", () => {
    expect(holds('< {"a":1,"kernel":{}}\n= {"a":2,"kernel":{}}\n', '"kernel":{')).toBe(true);
    expect(holds('< {"a":1}\n= {"a":2,"kernel":{}}\n', '"kernel":{')).toBe(false);
  });
});

describe("a case", () => {
  /** An app that keeps its last arguments. */
  const keeps = async (args: string[], cwd: string, env: Record<string, string>) => {
    writeFileSync(join(cwd, ".shop.json"), `${[...args, ...Object.values(env)].join(" ")}\n`, { mode: 0o600 });
    return { code: args.length, out: `${args.length}\n`, err: "", cost: { wall: 0, cpu: 0 } };
  };

  it("is right when what is printed, the exit code and the store are", async () => {
    const right = '# case: right\n$ ["a","b"]\n> 2\n? 2\n= a b\n& SHOP=x\n$ ["a"]\n> 1\n? 1\n= a x\n';
    expect(await playAll(parse(right), keeps)).toEqual([]);
  });

  it("is wrong when it leaves a `kernel` that no case holds the form of", async () => {
    const waits = async (args: string[], cwd: string) => {
      writeFileSync(join(cwd, ".shop.json"), `{"a":${args[0]},"kernel":{}}\n`, { mode: 0o600 });
      return { code: 0, out: "", err: "", cost: { wall: 0, cpu: 0 } };
    };
    const [wrong] = await playAll(parse('# case: one\n$ ["2"]\n'), waits);
    expect(wrong).toContain("the store has a `kernel`");
    const held = '# case: one\n< {"a":1,"kernel":{}}\n$ ["2"]\n= {"a":2,"kernel":{}}\n';
    expect(await playAll(parse(held), waits)).toEqual([]);
  });

  it("is right about a stop when its code is, whatever the message", async () => {
    const stops = async () => ({ code: 1, out: "", err: "error: E-CLAIM: no such day\n", cost: { wall: 0, cpu: 0 } });
    expect(await playAll(parse('# case: stop\n$ ["a"]\n~ E-CLAIM\n? 1\n'), stops)).toEqual([]);
    expect(await playAll(parse('# case: stop\n$ ["a"]\n~ E-RUNTIME\n? 1\n'), stops)).toHaveLength(1);
    expect(await playAll(parse('# case: stop\n$ ["a"]\n? 1\n'), stops)).toHaveLength(1);
  });

  it("is right about the log when each call adds its lines", async () => {
    const logs = (mode: number) => async (args: string[], cwd: string, env: Record<string, string>) => {
      if (env.SHOP_LOG !== undefined) {
        appendFileSync(join(cwd, env.SHOP_LOG), `{"rule":"${args[0]}"}\n`);
        // Said outright: a mode that is given at the making has the umask of whoever runs this taken off.
        chmodSync(join(cwd, env.SHOP_LOG), mode);
      }
      return { code: 0, out: "", err: "", cost: { wall: 0, cpu: 0 } };
    };
    const calls = '$ ["a"]\n& SHOP_LOG=calls\n$ ["b"]\n+ {"rule":"b"}\n$ ["c"]\n';
    expect(await playAll(parse(`# case: log\n${calls}+ {"rule":"c"}\n`), logs(0o600))).toEqual([]);
    expect(await playAll(parse(`# case: log\n${calls}`), logs(0o600))).toHaveLength(1);
    // It has what the store has.
    const [open] = await playAll(parse(`# case: log\n${calls}+ {"rule":"c"}\n`), logs(0o644));
    expect(open).toContain("others than its owner may open a file: calls has the mode 644");
  });

  it("has the time in a file that a variable names", async () => {
    const reads = async (_: string[], cwd: string, env: Record<string, string>) => {
      const out = `${readFileSync(env.SHOP_CLOCK ?? "", "utf8")}\n`;
      expect(env.SHOP_CLOCK?.startsWith(cwd)).toBe(true);
      return { code: 0, out, err: "", cost: { wall: 0, cpu: 0 } };
    };
    expect(await playAll(parse('# case: time\n@ 5\n$ ["a"]\n> 5\n@ 70\n$ ["a"]\n> 70\n'), reads)).toEqual([]);
  });

  it("kills the app once a file has a line that begins so", async () => {
    const asks = async (_: string[], cwd: string, __: Record<string, string>, dies?: () => boolean) => {
      expect(dies?.()).toBe(false);
      appendFileSync(join(cwd, "asked"), "begin\nask a 1\n");
      return { code: dies?.() ? 137 : 0, out: "", err: "", cost: { wall: 0, cpu: 0 } };
    };
    expect(await playAll(parse('# case: killed\n$ ["a"]\n^ asked ask a\n'), asks)).toEqual([]);
    expect(await playAll(parse('# case: not killed\n$ ["a"]\n^ asked ask b\n'), asks)).toHaveLength(1);
  });

  it("is played beside others, but never beside more than there are places", async () => {
    let [now, most] = [0, 0];
    const counts = async () => {
      most = Math.max(most, ++now);
      await Bun.sleep(5);
      now--;
      return { code: 0, out: "", err: "", cost: { wall: 0, cpu: 0 } };
    };
    const file = parse(Array.from({ length: 9 }, (_, i) => `# case: ${i}\n$ ["a"]\n`).join(""));
    const pool = new Pool(3);
    expect(await Promise.all([playAll(file, counts, pool), playAll(file, counts, pool)])).toEqual([[], []]);
    expect(most).toBe(3);
  });

  it("says the first thing that is not as written", async () => {
    const wrong = [
      '$ ["a"]\n> 2\n? 1',
      '$ ["a"]\n> 1\n! refused\n? 1',
      '$ ["a"]\n> 1',
      '$ ["a"]\n> 1\n? 1\n= b',
      '$ ["a"]\n> 1\n? 1\n= absent',
      "= x",
    ];
    const cases = wrong.map((steps, i) => `# case: ${i}\n${steps}\n`).join("");
    expect(await playAll(parse(cases), keeps)).toEqual([
      'runs.txt, 0: ["a"] prints "1\\n", not "2\\n"',
      'runs.txt, 1: ["a"] says "" on standard error, not "refused\\n"',
      'runs.txt, 2: ["a"] ends with 1, not 0',
      'runs.txt, 3: the store is "a\\n", not "b\\n"',
      'runs.txt, 4: the store is "a\\n", not no file',
      'runs.txt, 5: the store is no file, not "x\\n"',
    ]);
  });
});
