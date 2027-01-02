// Programs of the repository, each changed many times in a row as an agent changes it: `src/bin/hunt-steps --help`.
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../../gate/inputs.ts";
import { toolchain } from "../../gate/toolchain.ts";
import { ROOT } from "../../lib/files.ts";
import { countsOf } from "../counts.ts";
import { Rng } from "../rng.ts";
import type { Finding } from "../sides.ts";
import { away } from "./away.ts";
import { both } from "./both.ts";
import type { Files, Step } from "./draw.ts";
import { again, drawing, play } from "./play.ts";
import { filesIn, inTime, put, run } from "./ways.ts";

const HELP = `Usage: src/bin/hunt-steps [--seed N] [--programs N] [--steps N] [--both | --away] [--only I] [--from P] [--jobs N]

Takes small programs of the corpus and changes each many times in a row, as an agent does: a new name, another module, a field
more, another body, a declaration gone, some of it wrong on purpose. Each change is made three times, by \`spec-lang edit\`, by
the tool \`edit\` of \`spec-lang mcp\`, now and then in a session, and in an editor that has \`spec-lang lsp\`. After each:

  the three folders hold the same bytes, and a change that is refused is refused by all and leaves no trace
  the text is laid out, and \`test\` says with its kept results what it says without them
  \`edit\` names no check red that is not, and \`--dry-run\` says the same and writes nothing
  spec-lang.lock says of each declaration what it was called first
  \`prove --check\` refuses the ledger when \`prove\` would write another one, and only then

  --seed N      another draw of programs and changes (default 0)
  --programs N  how many sequences (default 50)
  --steps N     how many changes each has (default 20)
  --both        instead three processes on one folder: two that edit, and one that asks \`test\` all the while
  --away        instead other names and places, given as by a tool that knows nothing of spec-lang.lock, and then one guarantee
                less: \`land\` names it, and calls nothing weaker before
  --only I      sequence I of the seed alone
  --from P      each begins with program P of the corpus, and not with one that is drawn
  --whole       show what was found as it was drawn, without leaving steps out
  --jobs N      sequences at once (default 4)

What ended at a time limit is counted apart: it says nothing of the program. SPEC_LANG=<binary> asks that binary.
Exit 0 when something was asked and nothing was found, 1 otherwise.`;
const WORK = join(ROOT, "tmp/hunt/steps");
const MOST_BYTES = 5000;

/** Of every third sequence the ledger is asked too, which costs as much as the rest. */
const isProven = (index: number): boolean => index % 3 === 0;

/** The small programs of the corpus. */
function starts(): { name: string; files: Files }[] {
  const all = readdirSync(join(ROOT, "src/corpus"), { withFileTypes: true }).filter((d) => d.isDirectory());
  // A folder lists its files in an order of its own on each machine, and a seed says the same on all.
  const names = all.map((d) => d.name).sort();
  return names.flatMap((name) => {
    const files = new Map([...filesIn(join(ROOT, "src/corpus", name))].filter(([p]) => p.endsWith(".slg")));
    const size = [...files.values()].reduce((n, t) => n + t.length, 0);
    return size > 0 && size < MOST_BYTES ? [{ name, files }] : [];
  });
}

type Played = { steps: Step[]; finding?: Finding };

/** Fewer steps that show the same: each is left out once, from the first on. Those there are when the time is not enough. */
export async function fewer(steps: Step[], kind: string, play: (left: Step[]) => Promise<Played>): Promise<Step[]> {
  for (let i = 0; i < steps.length - 1; ) {
    const late = (at: string) => console.log(`\nnot cut down any further, for a time limit at \`${at}\``);
    const now = await inTime(play(steps.toSpliced(i, 1)), late);
    if (now === undefined) return steps;
    if (now.finding?.kind === kind) steps = now.steps;
    else i++;
  }
  return steps;
}

type Found = { index: number; name: string; files: Files; steps: Step[]; finding: Finding };

/** What was found by its kind, each with the sequence of the fewest steps: of several the first, whichever came to its end first. */
export function byKind(found: Found[]): { kind: string; those: Found[]; least: Found }[] {
  const kinds = Map.groupBy(
    found.toSorted((a, b) => a.index - b.index),
    (f) => f.finding.kind,
  );
  const least = (those: Found[]) => those.reduce((a, b) => (a.steps.length <= b.steps.length ? a : b));
  return [...kinds].map(([kind, those]) => ({ kind, those, least: least(those) }));
}

async function main(): Promise<number> {
  const { values } = parseArgs({
    options: {
      help: { type: "boolean", short: "h" },
      seed: { type: "string", default: "0" },
      programs: { type: "string", default: "50" },
      steps: { type: "string", default: "20" },
      only: { type: "string" },
      from: { type: "string" },
      jobs: { type: "string", default: "4" },
      whole: { type: "boolean", default: false },
      both: { type: "boolean", default: false },
      away: { type: "boolean", default: false },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const told = countsOf({ ...values, only: values.only ?? "0" }, { seed: 0, programs: 1, steps: 1, only: 0, jobs: 1 });
  if (typeof told === "string") {
    console.error(told);
    return 2;
  }
  const { seed, steps: most } = told;
  const spec = await toolchain(new Tree());
  mkdirSync(WORK, { recursive: true });
  const all = starts();
  const several = all.filter(({ files }) => files.size > 1);
  const from = all.find(({ name }) => name === values.from);
  if (values.from !== undefined && from === undefined) {
    console.error(`--from ${values.from}: no small program of src/corpus`);
    return 2;
  }
  const wanted = values.only === undefined ? Array.from({ length: told.programs }, (_, i) => i) : [told.only];
  const found: Found[] = [];
  /** `done`: those that came to their end and asked something on the way. */
  let [made, asked, done, less] = [0, 0, 0, 0];
  const late: string[] = [];
  const began = performance.now();
  const cache = mkdtempSync(join(WORK, "cache-"));
  const env = { spec, cache };
  await Promise.all(
    Array.from({ length: told.jobs }, async () => {
      for (let index = wanted.shift(); index !== undefined; index = wanted.shift()) {
        const r = new Rng(seed, index);
        const drawn = r.one(values.both ? several : all);
        const { name, files } = from ?? drawn;
        const work = mkdtempSync(join(WORK, "s-"));
        put(work, files);
        const ranOut = (at: string) => late.push(`${index} at \`${at}\``);
        // One that needs a library beside it has no start here.
        const start = await inTime(run(env, ["lir", work]), ranOut);
        rmSync(work, { recursive: true });
        if (start?.code !== 0) continue;
        asked++;
        const next = drawing(r, most);
        const played = values.away
          ? away(env, work, files, r)
          : values.both
            ? both(env, work, files, next, index % 2 === 0)
            : play(env, work, files, next, new Rng(seed, index, 1), isProven(index));
        const said = await inTime(played, ranOut);
        if (said === undefined) continue;
        const { steps, finding } = said;
        made += steps.length;
        if (steps.length > 0 || ("isAsked" in said && said.isAsked)) done++;
        if ("isAsked" in said && said.isAsked) less++;
        if (finding !== undefined) found.push({ index, name, files, steps, finding });
      }
    }),
  );
  const kinds = byKind(found);
  for (const { kind, those, least } of kinds) {
    const replayed = (left: Step[]) =>
      play(env, mkdtempSync(join(WORK, "s-")), least.files, again(left), new Rng(seed, least.index, 1), isProven(least.index));
    const steps = values.whole || values.both || values.away ? least.steps : await fewer(least.steps, kind, replayed);
    console.log(
      `\n== ${kind}\n   ${those.length} sequences (${those.map((t) => `${t.index} ${t.name}`).join(", ")}), this one from --seed ${seed} --only ${least.index}`,
    );
    console.log(steps.map((s) => `   ${JSON.stringify(s)}`).join("\n"));
    console.log(
      least.finding.said
        .split("\n")
        .slice(0, 60)
        .map((l) => `      ${l.slice(0, 220)}`)
        .join("\n"),
    );
    writeFileSync(join(WORK, `${seed}-${least.index}.json`), JSON.stringify({ name: least.name, steps }, null, 1));
  }
  rmSync(cache, { recursive: true, force: true });
  if (late.length > 0) console.log(`\n${late.length} sequences ended at a time limit, which says nothing of them: ${late.join(", ")}`);
  if (values.away) console.log(`\n${less} programs were asked about with something less`);
  console.log(
    `\n${kinds.length} kinds of findings: ${asked} sequences with ${made} steps, ${found.length} of them red, ${((performance.now() - began) / 1000).toFixed(0)} s`,
  );
  // One of its own may have nothing that can go.
  const isNothing = done === 0 || (values.away && less === 0 && values.only === undefined);
  if (isNothing) console.log("nothing was asked, which is no green one");
  return kinds.length === 0 && !isNothing ? 0 : 1;
}

if (import.meta.main) process.exit(await main());
