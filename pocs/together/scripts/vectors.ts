// Writes vectors/diamond-types.txt: histories with known ends, from the conformance tests of diamond-types, told as
// stories (../src/together/story.slg) and written down as transcripts (../../../scripts/poc/transcript.ts).
//
//   https://github.com/josephg/diamond-types, test_data/conformance.json.br, ISC licence, Copyright Joseph Gentle
//   bun scripts/vectors.ts <conformance.json.br> [how many of its 1000]
//
// In the file one agent goes on from several versions at once, which no person at a desk can. So each transaction gets
// a desk of its own, numbered in the order in which the file breaks ties: by agent, then by the agent's own count.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { brotliDecompressSync } from "node:zlib";

type Op = [at: number, cut: number, add: string];
export type Txn = { span: [number, number]; parents: number[]; agent: string; seqStart: number; ops: Op[] };
export type History = { txns: Txn[]; endContent: string };

/** The history as a story. At its end somebody hears everything and reads. */
export function story({ txns }: History): string {
  const byRank = [...txns].sort((a, b) => (a.agent < b.agent ? -1 : a.agent > b.agent ? 1 : a.seqStart - b.seqStart));
  const desk = new Map(byRank.map((t, i) => [t, i + 1]));
  const lines: string[] = [];
  const heard = new Set<Txn>();
  for (const t of txns) {
    const parents = t.parents.map((p) => {
      const of = txns.find((x) => x.span[1] === p + 1);
      if (!of) throw new Error(`no transaction ends at ${p}`);
      heard.add(of);
      return desk.get(of);
    });
    if (parents.length > 0) lines.push(`${desk.get(t)} hears ${parents.join(" ")}`);
    for (const [at, cut, add] of t.ops) lines.push(`${desk.get(t)} edits ${at} ${cut} ${add}`);
  }
  const last = txns.length + 1;
  const ends = txns.filter((t) => !heard.has(t)).map((t) => desk.get(t));
  return [...lines, `${last} hears ${ends.join(" ")}`, `${last} reads`].join("\n");
}

export function histories(file: string): History[] {
  const text = brotliDecompressSync(readFileSync(file)).toString();
  return text
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as History);
}

if (import.meta.main) {
  const [file, count = "6"] = process.argv.slice(2);
  if (!file) throw new Error("usage: bun scripts/vectors.ts <conformance.json.br> [how many]");
  const chosen = histories(file).slice(0, Number(count));
  const cases = chosen.map(
    (h, i) => `\n# case: line ${i + 1}\n$ ${JSON.stringify(["play", story(h)])}\n>j ${JSON.stringify(h.endContent)}\n`,
  );
  const head = `# Histories with known ends: the first ${chosen.length} lines of the conformance tests of diamond-types, told as stories.
# from: https://github.com/josephg/diamond-types, test_data/conformance.json.br (ISC licence, Copyright Joseph Gentle)
# Written by scripts/vectors.ts, which says how a line became a story. Do not edit.
`;
  writeFileSync(join(import.meta.dir, "../vectors/diamond-types.txt"), head + cases.join(""));
}
