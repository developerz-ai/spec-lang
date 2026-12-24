import { expect, test } from "bun:test";
import type { Reply } from "../corpus/reply.ts";
import { NO_ANSWER } from "../programs/board.ts";
import { fences, program, ratchet, wrong } from "./fences.ts";

const PAGE = `# A page

\`\`\`slg
fn a() -> Int = 1;
\`\`\`

<!-- slg
use text;
type B(n: Int);
-->
\`\`\`slg
fn b(x: B) -> Int = x.n;
\`\`\`

<!-- slg E-OPEN -->

\`\`\`slg
task t() = {}
\`\`\`

\`\`\`bash
ls
\`\`\`
`;

test("a fence has what the comment right above it holds, and only that one", () => {
  const [a, b, c, ...more] = fences(PAGE);
  expect(a).toEqual({ line: 4, source: "fn a() -> Int = 1;", around: "", shows: [] });
  expect(b).toEqual({ line: 12, source: "fn b(x: B) -> Int = x.n;", around: "use text;\ntype B(n: Int);", shows: [] });
  expect(c).toEqual({ line: 18, source: "task t() = {}", around: "", shows: ["E-OPEN"] });
  expect(more).toEqual([]);
  expect(() => fences("<!-- slg E-OPEN -->\nwords\n")).toThrow("line 2");
  const [apart] = fences("<!-- slg F-LAW card.slg -->\n```slg\nlaw l() = f();\n```\n", (file) => `fn of_${file}`);
  expect(apart).toMatchObject({ around: "fn of_card.slg", shows: ["F-LAW"] });
});

test("a piece of a file runs where that file does", () => {
  const page = '<!-- quote a.slg "fn a" "}" -->\n```slg\nfn a() -> Int = b();\n```\n';
  expect(fences(page)).toEqual([]);
  expect(fences(`${page}\n${PAGE}`)).toHaveLength(3);
});

test("the lines of a fence keep their numbers, and other modules have their own files", () => {
  const around = "use text;\nfn g() -> Int = 1;\n// sales/orders.slg\nuse text;\npub fn h() -> Int = 2;";
  expect([...program({ line: 1, source: "fn f() -> Int = g();", around, shows: [] })]).toEqual([
    ["main.slg", "use text; fn f() -> Int = g();\nfn g() -> Int = 1;\n\n"],
    ["sales/orders.slg", "use text;\npub fn h() -> Int = 2;"],
  ]);
});

test("a fence that begins with a vocabulary is a library, and what is around it uses it", () => {
  const source = "// vocab.slg: the words\nnote n();\n\n// pretend.slg: in tests\nhandler H() = {}";
  expect([...program({ line: 1, source, around: "use example;", shows: [] })]).toEqual([
    ["main.slg", "use example;"],
    ["../libs/example/vocab.slg", "// vocab.slg: the words\nnote n();\n\n"],
    ["../libs/example/pretend.slg", "// pretend.slg: in tests\nhandler H() = {}"],
  ]);
});

const said = (...codes: [string, string, number][]): Reply => ({
  ok: codes.length === 0,
  result: { stage: "check" },
  diagnostics: codes.map(([severity, code, line]) => ({ severity, code, message: "so", span: { start: { line } } })),
});

test("an error is wrong unless it is what the fence shows, and then its absence is", () => {
  const fence = { line: 10, shows: [] };
  expect(wrong(fence, said())).toEqual([]);
  expect(wrong(fence, said(["warning", "W-LINT-WHY", 1]))).toEqual([]);
  expect(wrong(fence, said(["error", "E-OPEN", 3]))).toEqual(["12: E-OPEN so"]);
  expect(wrong({ line: 10, shows: ["E-OPEN"] }, said(["error", "E-OPEN", 3]))).toEqual([]);
  expect(wrong({ line: 10, shows: ["E-OPEN"] }, said())).toEqual(["10: is there to show E-OPEN and does not"]);
  expect(wrong(fence, undefined)).toEqual([`10: ${NO_ANSWER}`]);
});

test("what is known to be wrong only shrinks", () => {
  const known = new Map([
    ["a.md", 3],
    ["b.md", 1],
    ["c.md", 2],
  ]);
  const { worse, least } = ratchet(
    known,
    new Map([
      ["a.md", 1],
      ["b.md", 2],
      ["d.md", 1],
      ["c.md", 0],
    ]),
  );
  expect(worse).toEqual(["b.md", "d.md"]);
  expect([...least]).toEqual([
    ["a.md", 1],
    ["b.md", 1],
  ]);
});
