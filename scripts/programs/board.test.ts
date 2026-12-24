import { expect, test } from "bun:test";
import { compare, lacking, NO_ANSWER, read, sections } from "./board.ts";

test("a program is named by its heading, and keeps the document's line numbers", () => {
  const doc = "# Tour\n\n## Web: pay for an order\n\n```slg\nfn a() -> Int = 1;\n```\n\n```text\nno\n```\n";
  const [one, ...rest] = sections(doc, "tour.md");
  expect(rest).toEqual([]);
  expect(one?.name).toBe("web");
  expect(one?.files.get("example.slg")?.split("\n").indexOf("fn a() -> Int = 1;")).toBe(5);
});

test("a fence that begins with the name of its file is a module of the program under that heading", () => {
  const fence = (source: string) => `\`\`\`slg\n${source}\n\`\`\`\n`;
  const orgs = fence("// postly/orgs.slg: who may speak\nconst A: Int = 1;");
  const [one, two] = sections(
    `## Hooks\n\n${orgs}\n${fence("use postly.orgs;")}\n## More\n\n${fence("// see a.slg\nconst B: Int = 1;")}`,
    "tour.md",
  );
  expect([...(one?.files.keys() ?? [])]).toEqual(["postly/orgs.slg", "example.slg"]);
  expect([two?.name, ...(two?.files.keys() ?? [])]).toEqual(["more", "example.slg"]);
  expect(() => sections(`## Hooks\n\n${fence("a")}\n${fence("b")}`, "tour.md")).toThrow("two programs are named hooks");
});

test("what a document says of a line that is missed belongs to the program above it", () => {
  const program = "```slg\nfn a() -> Int = 1;\n```\n";
  const [one] = sections(`## A\n\n${program}\nWithout the line \`x = 1;\`, \`a_law\` is false: so.\n`, "tour.md");
  expect(one?.without).toEqual([{ line: "x = 1;", check: "a_law" }]);
  expect(() => sections("## A\n\nWithout the line `x`, `y` is false.\n", "tour.md")).toThrow("tour.md:3");
  const files = new Map([["a.slg", "one;\n  x = 1;\ntwo;"]]);
  expect(lacking(files, "x = 1;").get("a.slg")).toBe("one;\n\ntwo;");
  expect(() => lacking(files, ";")).toThrow("3 lines have");
});

test("a program with errors says the stage they stop, with its codes counted", () => {
  const error = (code: string, line: number) => ({ severity: "error", code, message: "no `User` in scope", span: { start: { line } } });
  const diagnostics = [error("E-ARITY", 4), error("E-NAME-UNKNOWN", 5), error("E-NAME-UNKNOWN", 6)];
  expect(read(JSON.stringify({ ok: false, result: { stage: "check" }, diagnostics }))).toEqual({
    stage: "check",
    passed: 0,
    checks: 0,
    codes: [
      ["E-NAME-UNKNOWN", 2],
      ["E-ARITY", 1],
    ],
    first: "line 4: no `User` in scope",
  });
});

test("green is every check passed, a warning is no problem, and nothing printed is a crash", () => {
  const checks = [{ check: "a", status: "pass" }, { check: "b" }];
  const diagnostics = [{ severity: "warning", code: "W-LINT-USE", message: "x", span: null }];
  const tested = (passed: number) => read(JSON.stringify({ ok: true, result: { stage: "test", counts: { passed }, checks }, diagnostics }));
  expect(tested(2)).toEqual({ stage: "green", passed: 2, checks: 2, codes: [] });
  expect(tested(1).stage).toBe("test");
  expect(read("")).toMatchObject({ stage: "crashed", first: NO_ANSWER });
});

test("a program with a check that asked nothing is not green, though every check passed", () => {
  const checks = [{ check: "a", status: "pass" }];
  const message = "no call of `finish` was accepted";
  const diagnostics = [{ severity: "warning", code: "E-VACUOUS", message, span: { start: { line: 50 } } }];
  const reply = { ok: true, result: { stage: "test", counts: { passed: 1 }, checks }, diagnostics };
  expect(read(JSON.stringify(reply))).toEqual({
    stage: "vacuous",
    passed: 1,
    checks: 1,
    codes: [["E-VACUOUS", 1]],
    first: `line 50: ${message}`,
  });
});

test("the list of green programs grows in the order of the documents and says what it lost", () => {
  const all = ["seats", "todo", "web", "cli"];
  expect(compare(["web"], ["seats", "web"], all, all)).toEqual({ lost: [], won: ["seats"], names: ["seats", "web"] });
  expect(compare(["seats", "web"], ["cli"], all, all)).toEqual({ lost: ["seats", "web"], won: ["cli"], names: ["seats", "web", "cli"] });
  // One that did not run is not lost; one that no document has is.
  expect(compare(["seats", "web"], ["web"], all, ["web"]).lost).toEqual([]);
  expect(compare(["old"], [], all, ["web"])).toEqual({ lost: ["old"], won: [], names: ["old"] });
});
