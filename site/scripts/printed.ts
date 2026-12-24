// A rule of the front page's ledger, and what `spec-lang build` printed it as: cut out of the files in site/printed/,
// which site/bin/print writes and the leg `site-printed` of the gate holds to what the toolchain prints today.

import { join } from "node:path";
import { ROOT } from "../../scripts/lib/files.ts";
import { read } from "./book.ts";

export const LEDGER = "src/corpus/ledger/ledger.slg";
const RULE = "transfer";

export type Cut = { file: string; line: number; code: string };
export type Printed = Cut & { language: string; name: string };

const BACKENDS = [
  { language: "rust", name: "Rust", ending: "rs", comment: /^\s*\/\/\// },
  { language: "ts", name: "TypeScript", ending: "ts", comment: /^\s*(\/\*\*| \*)/ },
  { language: "ruby", name: "Ruby", ending: "rb", comment: /^\s*#/ },
  { language: "cpp", name: "C++", ending: "cpp", comment: /^\s*\/\// },
];

/** The rule as written: its notes, its head and its body; the line is that of its first note. */
export async function written(): Promise<Cut> {
  const lines = (await read(LEDGER)).split("\n");
  const head = lines.findIndex((l) => l.startsWith(`pub rule ${RULE}(`));
  if (head === -1) throw new Error(`${LEDGER} has no rule ${RULE}`);
  let from = head;
  while (lines[from - 1]?.startsWith("@")) from--;
  const to = lines.indexOf("}", head);
  return { file: LEDGER, line: from + 1, code: lines.slice(from, to + 1).join("\n") };
}

/** What each backend holds for the rule at a line of the ledger. */
export function printed(line: number): Promise<Printed[]> {
  // Every printer writes where a rule comes from into the comment above it.
  const origin = new RegExp(`\\b[Rr]ule\\b.*\\bledger\\.slg:${line}\\b`);
  return Promise.all(
    BACKENDS.map(async ({ language, name, ending, comment }) => {
      const file = `site/printed/ledger.${ending}`;
      const lines = (await Bun.file(join(ROOT, file)).text()).split("\n");
      const at = lines.findIndex((l) => origin.test(l) && comment.test(l));
      if (at === -1) throw new Error(`${file} says nowhere that it holds the rule at ledger.slg:${line}: run site/bin/print`);
      return { language, name, file, ...definition(lines, at, comment) };
    }),
  );
}

/** The definition under the comment that holds line `at`, without its indentation. */
function definition(lines: string[], at: number, comment: RegExp): { line: number; code: string } {
  let head = at;
  while (comment.test(lines[head] ?? "")) head++;
  const indent = /^\s*/.exec(lines[head] ?? "")?.[0] ?? "";
  const ends = [`${indent}}`, `${indent}end`];
  const to = lines.findIndex((l, i) => i > head && ends.includes(l));
  if (to === -1) throw new Error(`no end of the definition at line ${head + 1}`);
  return {
    line: head + 1,
    code: lines
      .slice(head, to + 1)
      .map((l) => l.slice(indent.length))
      .join("\n"),
  };
}
