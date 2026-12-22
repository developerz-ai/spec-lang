import { describe, expect, it } from "bun:test";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseRuns, playAll } from "./runs.ts";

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
      cases: [
        {
          name: "one",
          steps: [
            { kind: "env", name: "SHOP_STORE", value: "a=b" },
            { kind: "seed", text: "{}\n" },
            { kind: "call", args: ["add", "a b"], out: "1\na\tb\n", err: "no\n", code: 3 },
            { kind: "store", text: null },
            { kind: "call", args: ["list"], out: "", err: "", code: 0 },
          ],
        },
      ],
    });
  });

  it("refuses a line that is none, and a file that leaves something out", () => {
    for (const line of ["> before a call", '$ "add"', "$ add", "? x", "+ x", '>j "', "& no value"])
      expect(() => parse(`# case: one\n${line}\n`)).toThrow("runs.txt:5");
    expect(() => parse('# case: one\n$ ["a"]\n= x\n> late\n')).toThrow("runs.txt:7");
    for (const line of ["app go ShopGo", "app ts Twice", "bin", "bin other", "name shop"])
      expect(() => parse(`${line}\n`)).toThrow("runs.txt:4");
    expect(() => parse("")).toThrow("a case");
    expect(() => parseRuns(`${HEAD}# case: one\n`, ["ts", "ruby"])).toThrow("ruby too");
  });
});

describe("a case", () => {
  /** An app that keeps its last arguments. */
  const keeps = async (args: string[], cwd: string, env: Record<string, string>) => {
    writeFileSync(join(cwd, ".shop.json"), `${[...args, ...Object.values(env)].join(" ")}\n`);
    return { code: args.length, out: `${args.length}\n`, err: "", cost: { wall: 0, cpu: 0 } };
  };

  it("is right when what is printed, the exit code and the store are", async () => {
    const right = '# case: right\n$ ["a","b"]\n> 2\n? 2\n= a b\n& SHOP=x\n$ ["a"]\n> 1\n? 1\n= a x\n';
    expect(await playAll(parse(right), keeps)).toEqual([]);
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
