// Texts that are nearly programs, or none at all: whatever a file holds, a command answers with a diagnostic.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, treeFiles } from "../lib/files.ts";
import type { Rng } from "./rng.ts";

const TOKEN = /\p{L}[\p{L}\p{N}_]*|"(?:[^"\\\n]|\\.)*"|\d[\w.]*|\.\.[=<]|->|=>|[=!<>]=|\s+|[^\s\w]/gu;
const WORDS = [
  ..."else then where mod band if fail not in and match let use pub machine foreign return for while var own mut ref".split(" "),
  ..."type fn rule state law test task event flow app note kind handler const".split(" "),
  ..."=> -> → == = ; { } ( ) [ ] , : . | ^ ² ..= ± @ ? - * / < ¬ ∈".split(" "),
  ...[
    '"x"',
    're"y"',
    'b"\\xff"',
    'date"2026-02-30"',
    'url"a"',
    '"{',
    '"\\u{110000}"',
    "1e999",
    "0x",
    "9".repeat(60),
    "1.5USD",
    "5u8",
    "3d",
  ],
  ...[
    "self",
    "it",
    "result",
    "old",
    "by",
    "now()",
    "none",
    "Some(",
    "Map(",
    "Trace[",
    "?hole",
    "//",
    "/*",
    "\u0000",
    "\ufeff",
    "é",
    "\u202e",
  ],
];

export type Text = { name: string; bytes: Uint8Array };

const utf8 = new TextEncoder();

/** Tasks that start each other for ever: each answer takes seconds, so a limit on a slow machine would say nothing of a text. */
const ENDLESS = "src/corpus/world-no-end/";

/** The programs of the repository that texts are made of. */
export const sources = (): string[] =>
  treeFiles()
    .filter((f) => /^(src\/(corpus|golden)|docs\/learn|libs|pocs\/[^/]+\/src)\/.*\.slg$/.test(f) && !f.startsWith(ENDLESS))
    .map((f) => readFileSync(join(ROOT, f), "utf8"))
    .filter((text) => text.length < 20_000);

/** One change of a list of tokens. */
function changed(r: Rng, tokens: string[], others: string[]): void {
  const [at, to] = [r.int(0, tokens.length - 1), r.int(0, tokens.length - 1)];
  const here = tokens[at] ?? "";
  r.one([
    () => tokens.splice(at, 1),
    () => tokens.splice(at, r.int(2, 12)),
    () => tokens.splice(at, 0, r.one(WORDS)),
    () => tokens.splice(at, 1, r.one(WORDS)),
    () => tokens.splice(at, 1, tokens[to] ?? ""),
    () => tokens.splice(at, 0, here),
    () => tokens.splice(at, 0, ...others.slice(to % others.length, (to % others.length) + r.int(1, 20))),
  ])();
}

/** A program of the repository with a few changes, now and then cut off or with bytes that are no text. */
export function mutant(r: Rng, all: string[]): Uint8Array {
  const words = (text: string): string[] => text.match(TOKEN) ?? [];
  const [tokens, others] = [words(r.one(all)), words(r.one(all))];
  for (let i = r.int(1, 4); i > 0; i--) changed(r, tokens, others);
  const bytes = utf8.encode(tokens.join(""));
  if (r.chance(0.1)) return bytes.slice(0, r.int(0, bytes.length));
  if (r.chance(0.05)) bytes[r.int(0, bytes.length - 1)] = r.int(128, 255);
  return bytes;
}

/** What nobody writes: nesting without an end, a line without one, bytes that are no text. */
export function monsters(): Text[] {
  // Deeper than a parser goes, and as deep as it takes: then whoever comes behind it has to.
  return [...nested(10_000), ...nested(900), ...long()];
}

function nested(deep: number): Text[] {
  const within = (open: string, inner: string, close: string) => open.repeat(deep) + inner + close.repeat(deep);
  const fn = (body: string) => `fn f(x: Int) -> Int = ${body};\n`;
  const texts: [string, string][] = [
    ["brackets", fn(within("(", "x", ")"))],
    ["lists", `const a: Int = ${within("[", "1", "]")}.size;`],
    ["signs", fn(`${"-".repeat(deep)}x`)],
    ["nots", `fn f(x: Bool) -> Bool = ${"not ".repeat(deep)}x;`],
    ["ifs", fn(`${"if true then 1 else ".repeat(deep)}2`)],
    ["elses", fn(`x${" else x".repeat(deep)}`)],
    ["sums", fn(`x${" + x".repeat(deep)}`)],
    ["powers", fn(`x${" ^ x".repeat(deep)}`)],
    ["implied", `fn f(x: Bool) -> Bool = x${" implies x".repeat(deep)};`],
    ["compared", `fn f(x: Int) -> Bool = x${" <= x".repeat(deep)};`],
    ["members", fn(`x${".abs()".repeat(deep)}`)],
    ["indexes", fn(`x${"[0]".repeat(deep)}`)],
    ["lambdas", `fn f() = ${"x => ".repeat(deep)}1;`],
    ["blocks", `rule f() = ${within("{ if true ", "{ }", " }")}`],
    ["matches", fn(within("match x { _ => ", "1", "; }"))],
    ["types", `state s: ${within("List[", "Int", "]")};`],
    ["options", `type T = ${within("Option[", "Int", "]")};\ntest t(x: T) = { assert x == x; }`],
    ["patterns", `fn f(x: Int) -> Bool = x.is(${within("Some(", "_", ")")});`],
    ["children", within("type T(a: Int) {", "", "}")],
    ["holes", `const t: Text = "${"{".repeat(deep)}";`],
  ];
  return texts.map(([name, text]) => ({ name: `${deep} ${name}`, bytes: utf8.encode(text) }));
}

function long(): Text[] {
  const texts: [string, string][] = [
    ["unclosed", "(".repeat(100_000)],
    ["closed", ")".repeat(100_000)],
    ["quotes", '"'.repeat(100_001)],
    ["names", `const ${"a".repeat(1_000_000)}: Int = 1;`],
    ["digits", `const a: Int = ${"9".repeat(1_000_000)};`],
    ["fraction", `const a: Decimal = 0.${"9".repeat(100_000)};`],
    ["exponent", "const a: Float = 1e99999999999999999999;"],
    ["one line", `const a: List[Int] = [${"1, ".repeat(350_000)}1];`],
    ["one text", `const a: Text = "${"é😀".repeat(170_000)}";`],
    ["comment", `// ${"x".repeat(1_000_000)}`],
    ["notes", `${'@why("a") '.repeat(20_000)}fn f() = 1;`],
    ["parameters", `fn f(${Array.from({ length: 2_000 }, (_, i) => `a${i}: Int`).join(", ")}) -> Int = a0;`],
    ["declarations", Array.from({ length: 3_000 }, (_, i) => `const a${i}: Int = ${i === 0 ? 1 : `a${i - 1}`};`).join("\n")],
    ["alternatives", `type T = ${Array.from({ length: 5_000 }, (_, i) => `A${i}`).join(" | ")};\ntest t(x: T) = { assert x == x; }`],
    ["empty", ""],
    ["nothing", "\u0000".repeat(1000)],
    ["a mark", "\ufefffn f() -> Int = 1;"],
    ["returns", "fn f() -> Int = 1;\r\ntest t = { f() -> 1; }\r"],
    ["turned", "fn \u202ef() -> Int = 1;"],
  ];
  const broken: [string, number[]][] = [
    ["no text", [0xff, 0xfe, 0x00]],
    ["half a letter", [...utf8.encode("fn f() -> Text = "), 0x22, 0xc3, 0x22, 0x3b]],
    ["a surrogate", [...utf8.encode("// "), 0xed, 0xa0, 0x80]],
  ];
  return [
    ...texts.map(([name, text]) => ({ name, bytes: utf8.encode(text) })),
    ...broken.map(([name, bytes]) => ({ name, bytes: new Uint8Array(bytes) })),
  ];
}

/** The smallest part of a text of which `holds` still is true: chunks go, then single tokens. */
export async function shortened(bytes: Uint8Array, holds: (some: Uint8Array) => Promise<boolean>): Promise<Uint8Array> {
  const text = new TextDecoder("utf-8", { fatal: false }).decode(bytes);
  if (!(await holds(utf8.encode(text)))) return bytes;
  let tokens: string[] = text.match(TOKEN) ?? [];
  for (let n = Math.ceil(tokens.length / 2); n >= 1; n = n === 1 ? 0 : Math.ceil(n / 2)) {
    for (let i = 0; i < tokens.length; ) {
      const left = [...tokens.slice(0, i), ...tokens.slice(i + n)];
      if (await holds(utf8.encode(left.join("")))) tokens = left;
      else i += n;
    }
  }
  return utf8.encode(tokens.join(""));
}
