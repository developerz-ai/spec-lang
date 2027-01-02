// Programs nobody would write, asked of every side (src/README.md, "Generated programs"). Usage: src/bin/hunt --help.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { endAll } from "../corpus/process.ts";
import { TARGETS } from "../corpus/target.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { fewNames, type Names, renamed, without } from "./again.ts";
import { CACHE, CHANGED, changed, EDIT, edits, JOBS, kept, renamer } from "./change.ts";
import { Forms } from "./forms.ts";
import { front, layout } from "./front.ts";
import { mended, type Placed } from "./mend.ts";
import { parted } from "./modules.ts";
import { program } from "./program.ts";
import { Rng } from "./rng.ts";
import { shrink } from "./shrink.ts";
import { type Answer, type Finding, type Said, SILENT, Sides, WORK } from "./sides.ts";
import { counted, inWords, leastOf, quiet, Tally } from "./tally.ts";
import { isList, type Node, render } from "./tree.ts";
import { met, PROVE, promised, proofs, provingOf, type Told, VERBS, verbs } from "./verbs.ts";

/** The sides that may be left out: without the engine there is nothing to hold them against. */
const LEAVABLE = ["lir", "tree", "fmt", PROVE, "long", VERBS, JOBS, CHANGED, EDIT, CACHE];

const HELP = `Usage: src/bin/hunt [--seed N] [--programs N] [--texts N] [--target ${Object.keys(TARGETS).join("|")}]... [--sample N]

Makes whole programs from a seed and compares what the engine, the LIR evaluator and the printed code of each named
target say of them. A program that \`fmt\` has laid out, whose names are others, whose declarations stand in another
order or in two modules, or that is asked about with a warm cache or with many jobs has to say the same, and what
\`edit\` breaks it names. The commands that read a program answer, \`prove\` and \`diff\` say nothing that a run denies, \`retrace\` finds what is
wrong with a log and nothing else, and \`land\` calls nothing weaker in a program that only looks another.
What differs is cut to the smallest program that shows it. Texts that are nearly programs go to every command, the
language server and the tools of a model: each answers, whatever a text holds.

  --seed N      which programs and texts (default 0); the same number makes the same ones
  --programs N  how many programs (default 300)
  --only I      program I of the seed alone, and no texts
  --texts N     how many texts, beside those of a size nobody writes (default 0, and none of either)
  --target T    also ask this printer (repeatable; default: none)
  --sample N    how many of the programs a printer is asked about (default 50)
  --show        print the program of --only as the checker takes it, and ask nothing else
  --without S   leave this side out: ${LEAVABLE.join(", ")} (repeatable; default: none)
  --forms       print for every form of the language with which others it met, in how many programs and of how many of
                these \`prove\` was asked, and with which it never did
  --least S=N   end with 1 when side S gave fewer than N answers: engine, lir, prove, a target of this run, or texts
                (repeatable; default: 1 of each that this run asks, with --only none of \`prove\`)
  --whole       show what was found as it was made, without cutting it down
  --json        the last line as one JSON object
  --jobs N      processes at once (default 2)

The last line says of the engine (\`test\`), the LIR, the engine without closures, \`prove\` and each target how many programs it
was asked about, how many got no answer, how many have a write that only a rare call meets, and in how many of these that
call breaks a claim: how much a run without findings stands for.
What is found is kept in tmp/hunt/found/. SPEC_LANG=<binary> asks that binary.
Exit 0 when nothing was found and every side gave the answers that --least needs, 1 otherwise, 2 on usage.`;

/** Of so many programs one is asked again after changes that must not matter, one by the other commands: ten runs each. The
 * others are asked again when their locals share a few names. */
const EVERY = 4;

/** How long one finding is cut down at most: a small program now says more than the smallest one in an hour. */
const CUTTING_MS = 180_000;

/** Rounds of cutting out what the checker refuses, before a program is given up. It names one mistake of a body at a time:
 * with 20 rounds 11 of the first 200 programs of seed 1902 were given up, with 60 none. */
const MENDS = 60;

type Made = { index: number; tree: Node; bounded?: boolean };
type Found = Made & { finding: Finding };

/** A program as a printer gets it: every second one with names that are words of the languages, one in four in two modules. */
async function told(sides: Sides, { index, tree }: Made, seed: number): Promise<string> {
  if (index % 2 === 1) return renamer(seed)(render(tree));
  return index % 4 === 2 && isList(tree) ? sides.declared(parted(tree.items.map(render))) : render(tree);
}

/** `changes`: with those that must not matter. `reads`: by the other commands. */
type Ask = { seed: number; index: number; changes: boolean; reads: boolean; shares: boolean };
const asks = (seed: number, index: number): Ask => ({
  seed,
  index,
  changes: index % EVERY === 0,
  reads: index % EVERY === 1,
  shares: index % EVERY > 1,
});

/** Who was asked about how many programs. What is asked to cut a finding down is not in it. */
const tally = new Tally();
/** The sides that nobody asks: one whose fault is known says the same of a hundred programs. */
const left = new Set<string>();

/** To cut a finding down asks again, and counts nothing. */
const UNTOLD: Told = { levels: () => undefined, partly: () => undefined };

/** What all sides say of a program, or the one that said `sought`; `refused` when it is none. */
async function look(sides: Sides, tree: Node, { seed, index, changes, reads }: Ask, sought?: Finding): Promise<Answer> {
  const isAsked = (side: string): boolean => !left.has(side) && (sought === undefined || sought.side === side);
  const heard = (side: string, said: Said): Finding | undefined => {
    if (sought === undefined) tally.asked(side, index, said === SILENT);
    return said === SILENT ? undefined : said;
  };
  const answer = await sides.written(render(tree), async (path): Promise<Answer> => {
    const engine = await sides.engine(path);
    if (engine.refused !== undefined) {
      // Without an error it was out of time.
      if (engine.refused.length === 0) heard("engine", SILENT);
      return engine;
    }
    const wrong = engine.finding ?? promised(engine);
    heard("engine", wrong);
    if (engine.checks === undefined || wrong !== undefined) return { ...engine, finding: wrong };
    const isMet = met(engine);
    if (isMet !== undefined && sought === undefined) tally.wrote(index, isMet);
    const ask = async (side: string, say: () => Promise<Said>) => (isAsked(side) ? heard(side, await say()) : undefined);
    const { checks } = engine;
    const tell: Told = {
      levels: (levels) => tally.said(index, levels),
      partly: (claims) => tally.partly(index, claims),
    };
    const finding =
      (await ask("lir", () => sides.lir(path, checks))) ??
      (await ask("tree", () => sides.byTree(path, checks))) ??
      (index % EVERY === 3 ? await ask("long", () => sides.long(path)) : undefined) ??
      (isAsked("fmt") ? await layout(sides, path, engine) : undefined) ??
      (reads || isMet !== undefined
        ? await ask(PROVE, () => proofs(sides, path, provingOf(index), engine, sought === undefined ? tell : UNTOLD))
        : undefined);
    return { ...engine, finding };
  });
  if (answer.refused !== undefined || answer.finding !== undefined) return answer;
  if (reads && isAsked(VERBS)) return { ...answer, finding: await verbs(sides, tree, answer) };
  if (!changes) return answer;
  const more: [string, () => Promise<Finding | undefined>][] = [
    [JOBS, async () => heard(JOBS, await sides.written(render(tree), (path) => sides.atOnce(path, answer.checks ?? new Map())))],
    [CHANGED, () => changed(sides, tree, seed, sought?.change)],
    [EDIT, () => edits(sides, tree, seed)],
    [CACHE, () => kept(sides, tree, seed)],
  ];
  for (const [side, ask] of more) {
    const finding = isAsked(side) ? await ask() : undefined;
    if (finding !== undefined) return { ...answer, finding };
  }
  return answer;
}

type Taken = { tree: Node; finding?: Finding; bounded?: boolean };

/** The first of a row of programs that the checker takes, or what the engine did wrong on the way. */
async function taken(sides: Sides, ask: Ask, tree: Node, next: (refused: Placed[], round: number) => Node | undefined) {
  let now: Node | undefined = tree;
  for (let round = 0; round < MENDS && now !== undefined; round++) {
    const at: Node = now;
    const { refused, finding, bounded } = await look(sides, at, ask);
    if (refused === undefined) return { tree: at, finding, bounded };
    now = next(refused, round);
  }
  return undefined;
}

/** Program `index` of the seed as the checker takes it; its locals share a few names where it takes that too. */
async function sound(sides: Sides, index: number, ask: Ask): Promise<Taken | undefined> {
  let own = program(ask.seed, index);
  const made = await taken(sides, ask, own, (refused, round) => {
    const cut = mended(own, refused, round >= MENDS / 2);
    if (cut !== undefined) own = cut;
    return cut;
  });
  if (made === undefined || made.finding !== undefined || !ask.shares) return made;
  let names: Names | undefined = fewNames(own, new Rng(ask.seed, index, 1));
  const shared = await taken(sides, ask, renamed(own, names), (refused) => {
    names = names && without(own, names, refused);
    return names && renamed(own, names);
  });
  return shared ?? made;
}

const same = (a: Finding, b: Said): boolean => b !== undefined && b !== SILENT && a.side === b.side && a.kind === b.kind;

/** The smallest program that shows the same. */
function smallest(sides: Sides, ask: Ask, { index, tree, finding }: Found): Promise<Node> {
  const here = (some: Node[]) => Promise.all(some.map(async (n) => same(finding, (await look(sides, n, ask, finding)).finding)));
  const began = performance.now();
  const late = () => performance.now() - began > CUTTING_MS;
  if (!(finding.side in TARGETS)) return shrink(tree, here, sides.slots * 4, late);
  const there = async (some: Node[]): Promise<boolean[]> => {
    const texts = await Promise.all(some.map((tree) => told(sides, { index, tree }, ask.seed)));
    const taken = await Promise.all(texts.map((t) => sides.written(t, async (p) => (await sides.engine(p)).checks !== undefined)));
    const asked = texts.filter((_, i) => taken[i]);
    const said = asked.length === 0 ? [] : await sides.target(finding.side, asked);
    return texts.map((t) => same(finding, said[asked.indexOf(t)]));
  };
  return shrink(tree, there, 40, late);
}

function keep(name: string, bytes: string | Uint8Array): string {
  mkdirSync(join(WORK, "found"), { recursive: true });
  writeFileSync(join(WORK, "found", name), bytes);
  return `tmp/hunt/found/${name}`;
}

const indented = (text: string, lines: number): string =>
  text
    .split("\n")
    .slice(0, lines)
    .map((l) => `   ${l.slice(0, 240)}`)
    .join("\n");

/** Says each kind of finding once, with the smallest program that shows it. */
async function report(sides: Sides, seed: number, found: Found[], whole: boolean): Promise<number> {
  const kinds = new Map<string, Found[]>();
  for (const f of found.sort((a, b) => a.index - b.index)) kinds.set(f.finding.kind, [...(kinds.get(f.finding.kind) ?? []), f]);
  for (const [kind, all] of kinds) {
    const least = all.reduce((a, b) => (render(a.tree).length <= render(b.tree).length ? a : b));
    const { side, said } = least.finding;
    const name = `${side}_${seed}_${least.index}`;
    const text = async (tree: Node) => (side in TARGETS ? told(sides, { ...least, tree }, seed) : render(tree));
    const path = keep(`${name}_whole.slg`, await text(least.tree));
    console.log(
      `\n== ${side}: ${kind}\n   ${all.length} programs (${all.map((f) => f.index).join(", ")}), this one from --seed ${seed} --only ${least.index} (${path})`,
    );
    console.log(indented(said, 12));
    if (whole) continue;
    const small = await text(await smallest(sides, asks(seed, least.index), least));
    keep(`${name}.slg`, small);
    console.log(small);
  }
  return kinds.size;
}

async function main(): Promise<number> {
  const { values } = parseArgs({
    options: {
      help: { type: "boolean", short: "h" },
      seed: { type: "string", default: "0" },
      programs: { type: "string", default: "300" },
      only: { type: "string" },
      texts: { type: "string", default: "0" },
      target: { type: "string", multiple: true, default: [] },
      sample: { type: "string", default: "50" },
      show: { type: "boolean", default: false },
      whole: { type: "boolean", default: false },
      json: { type: "boolean", default: false },
      without: { type: "string", multiple: true, default: [] },
      least: { type: "string", multiple: true, default: [] },
      forms: { type: "boolean", default: false },
      jobs: { type: "string", default: "2" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const numbers = [values.seed, values.programs, values.sample, values.jobs, values.texts, values.only ?? "0"].map(Number);
  const [seed = 0, count = 0, sample = 0, jobs = 0, texts = 0, only = 0] = numbers;
  const { without, target: targets } = values;
  const least = leastOf({ without, targets, texts, isOne: values.only !== undefined }, values.least);
  if (
    !numbers.every((n) => Number.isInteger(n) && n >= 0) ||
    jobs === 0 ||
    values.target.some((t) => !(t in TARGETS)) ||
    values.without.some((s) => !LEAVABLE.includes(s)) ||
    least === undefined
  ) {
    console.error(HELP);
    return 2;
  }
  for (const side of values.without) left.add(side);
  const began = performance.now();
  const spent = () => `${((performance.now() - began) / 1000).toFixed(0)} s`;
  const sides = new Sides(await toolchain(new Tree()), WORK, jobs);
  const indexes = values.only === undefined ? Array.from({ length: count }, (_, i) => i) : [only];
  if (values.show) {
    const made = await sound(sides, only, { ...asks(seed, only), changes: false, reads: false });
    console.log(made === undefined ? "the checker takes nothing of it" : render(made.tree));
    return 0;
  }
  const found: Found[] = [];
  const good: Made[] = [];
  await Promise.all(
    indexes.map(async (index) => {
      const made = await sound(sides, index, asks(seed, index));
      if (made?.finding !== undefined) found.push({ index, tree: made.tree, finding: made.finding });
      else if (made !== undefined) good.push({ index, tree: made.tree, bounded: made.bounded });
    }),
  );
  const taken = good.length + found.length;
  console.log(`engine, lir and the commands: ${taken} of ${indexes.length} programs taken, ${found.length} with a finding (${spent()})`);
  let kinds = await report(sides, seed, found, values.whole);

  const chosen = good
    .filter((m) => m.bounded !== true)
    .sort((a, b) => a.index - b.index)
    .slice(0, sample);
  /** Of each target that did not answer of every program, why, and how often. */
  const silent: Record<string, Record<string, number>> = {};
  for (const target of values.target) {
    const texts = await Promise.all(chosen.map((m) => told(sides, m, seed)));
    // To cut down what the target before it found has asked, too, and that is not counted.
    sides.whySilent.length = 0;
    const said = await sides.target(target, texts);
    const reasons = counted(sides.whySilent);
    if (reasons.length > 0) silent[target] = Object.fromEntries(reasons);
    const wrong = chosen.flatMap((m, i) => {
      const finding = said[i];
      tally.asked(target, m.index, finding === SILENT);
      return finding === undefined || finding === SILENT ? [] : [{ ...m, finding }];
    });
    console.log(
      `\n${target}: ${chosen.length} programs asked, ${said.filter((s) => s === SILENT).length} without an answer, ${wrong.length} with a finding (${spent()})`,
    );
    for (const [why, n] of reasons) console.log(`   ${n} without an answer: ${why}`);
    kinds += await report(sides, seed, wrong, values.whole);
  }

  const written = values.only === undefined ? texts : 0;
  if (written > 0) {
    const odd = await front(sides, seed, written, true);
    console.log(`\nfront end: ${written} texts asked, ${odd.length} with a finding (${spent()})`);
    for (const [i, { text, finding }] of odd.entries()) {
      const path = keep(`text_${seed}_${i}.slg`, text.bytes);
      console.log(`\n== ${finding.side}: ${finding.kind}\n   ${text.name} (${path})\n${indented(finding.said, 6)}`);
      console.log(indented(new TextDecoder().decode(text.bytes), 12));
    }
    kinds += odd.length;
  }
  if (values.forms) {
    const forms = new Forms();
    for (const { index, tree } of [...good, ...found]) if (isList(tree)) forms.drawn(index, tree.items.map(render));
    console.log(`\nForms that met, in so many programs/of which \`prove\` was asked:\n${forms.inWords(tally.heard(PROVE))}`);
  }
  const counts = tally.counts();
  const seconds = Math.round((performance.now() - began) / 1000);
  const [claims, rows] = [tally.ofClaims(), tally.ofRows()];
  const said = Object.entries(claims.levels).map(([level, n]) => `${n} ${level}`);
  console.log(`\nclaims and laws that \`prove\` was asked for: ${claims.claims} in ${claims.programs} programs, ${said.join(", ")}`);
  console.log(
    `claims of a \`fn\` over rows that are somebody's: ${rows.claims} in ${rows.programs} programs, ${rows.broken} broken by a call for a part of the rows, ${rows.proven} proven`,
  );
  if (values.json)
    console.log(JSON.stringify({ seed, programs: indexes.length, taken, texts, kinds, seconds, asked: counts, silent, claims, rows }));
  else console.log(`\n${kinds} kinds of findings in ${seconds} s. Programs asked about: ${inWords(counts)}`);
  // A text without an answer is a finding.
  const missing = quiet({ ...counts, texts: { asked: written, silent: 0 } }, least);
  for (const line of missing) console.error(`says too little: ${line}`);
  if (kinds > 0 || missing.length > 0) return 1;
  if (!values.json) asked(taken, "programs that nobody wrote");
  if (!values.json && written > 0) asked(written, "texts that nobody wrote");
  return 0;
}

for (const signal of ["SIGINT", "SIGTERM"] as const)
  process.on(signal, () => {
    endAll();
    process.exit(130);
  });
process.exit(await main());
