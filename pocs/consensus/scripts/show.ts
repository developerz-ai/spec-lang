// Replays a history in the terminal, move by move, up to the law it breaks: bun scripts/show.ts <mistake|file> [--step]
//   <mistake>   a name of mistakes/table.json: its history, on the program with the mistake planted
//   <file>      any history, on the program as it is
//   --step      waits for Enter before each move
import { existsSync, readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { history, lawText, load, mistakes, planted } from "./lib/mistakes.ts";
import { type Frame, frames, type ServerView } from "./lib/replay.ts";

const { values, positionals } = parseArgs({ allowPositionals: true, options: { step: { type: "boolean", default: false } } });
const [name = ""] = positionals;
const mistake = mistakes.find((m) => m.name === name);
if (!mistake && !existsSync(name)) {
  console.error(`usage: bin/consensus show <${mistakes.map((m) => m.name).join("|")}|file> [--step]`);
  process.exit(2);
}

const line = (s: ServerView): string => {
  const cells = s.log.map((e) => `${e.term}:${e.text}`);
  const log = [...cells.slice(0, s.committed), "|", ...cells.slice(s.committed)].join(" ");
  return `      S${s.no}  ${s.role.toLowerCase().padEnd(9)}  term ${s.term}  vote ${s.vote === null ? "- " : `S${s.vote}`}  ${log}`;
};
const text = ({ what, world }: Frame, i: number): string =>
  [
    `${String(i).padStart(3)}  ${what}`,
    ...world.servers.map(line),
    ...world.net.map((m) => `           S${m.from} -> S${m.to}  term ${m.term}: ${m.says}`),
  ].join("\n");

if (mistake) console.log(`${mistake.about}\n${mistake.known}\n`);
const all = frames(await (mistake ? planted(mistake) : load()), mistake ? history(name) : readFileSync(name, "utf8"));
for (const [i, frame] of all.entries()) {
  if (i > 0 && values.step) prompt("");
  console.log(text(frame, i));
}
const broken = all.at(-1)?.broken ?? [];
for (const law of broken) console.log(`\nbroken: ${law}\n  ${lawText(law)}`);
if (broken.length === 0) console.log("\nno law is broken");
