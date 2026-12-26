// Tasks that lose answers and are tried again, asked of the engine: `src/bin/hunt-tries --help`.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { capture } from "../../corpus/process.ts";
import { Tree } from "../../gate/inputs.ts";
import { toolchain } from "../../gate/toolchain.ts";
import { ROOT } from "../../lib/files.ts";
import { countsOf } from "../counts.ts";
import { Rng } from "../rng.ts";
import { LIMITS } from "../sides.ts";
import { draw, less, type Shop, textOf } from "./shop.ts";
import { type Ask, again, alone, type Diag, type Red, tried, UNCLAIMED, type Unclaimed, unclaimed, WORLDS } from "./world.ts";

const HELP = `Usage: src/bin/hunt-tries [--seed N] [--programs N] [--only I] [--jobs N] [--least N] [--refused]

Draws shops whose task reads a place, asks somebody outside by \`http.call\`, and books what it read or made of it. The check
refuses those where a step may not be repeated, E-OPEN. Each one that it lets through is run in the engine without a fault, and
then with answers lost: each of the first seven alone, each two of these, and as many in a row as there are tries, from each of
the first four on, after which somebody starts it again; an answer behind the seventh is lost only in such a row. Then:

  a run that lost answers and ended well leaves the states, and has asked for the things, of the run that lost none
  no try fails for another reason than a lost answer, where the run that lost none ended well

Some ask for the same once more at once where nobody answered, under the same key or another one. It does not see one thing that
is asked for under two keys in every run, an answer that comes late, a crash, somebody else's rule in between, or a task that
catches a failure and does something else. What only a body says besides is counted and no finding, and so are
the kinds that docs/decisions/023 names as not claimed; they are printed with their numbers, and what to look at:

${Object.values(UNCLAIMED)
  .map(([kind]) => `  ${kind}`)
  .join("\n")}

  --seed N      another draw (default 0)
  --programs N  how many shops are drawn (default 1000); about one in six is let through
  --only I      shop I of the seed alone, and what is said of it
  --jobs N      how many at once (default 4)
  --least N     red when fewer were let through and had a run to compare
  --refused     instead those that the check refuses: how many of them do leave another world, which shows that this here can
                see one, and how many do not, which were refused though these runs find nothing. Red under --least alone, which
                counts those that leave another world

SPEC_LANG=<binary> asks that binary. Exit 0 when nothing was found, 1 otherwise.`;
const WORK = join(ROOT, "tmp/hunt/tries");
const FOUND = join(ROOT, "tmp/hunt/found");
const ANOTHER = "another world";

class Asker {
  private readonly own = mkdtempSync(join(WORK, "s-"));
  private nth = 0;

  constructor(private readonly spec: string) {
    process.on("exit", () => rmSync(this.own, { recursive: true, force: true }));
  }

  /** What `test` says of a program, as JSON. */
  readonly ask: Ask = async (text) => {
    const path = join(this.own, `shop${this.nth++}.slg`);
    writeFileSync(path, text);
    const ran = await capture([this.spec, "test", path, "--json", "--no-mends", "--no-cache", "--jobs", "1"], LIMITS);
    rmSync(path);
    if (ran.ended !== undefined || !ran.out.startsWith("{")) throw new Error(`no answer: ${ran.err.slice(0, 500)}\n${text}`);
    return ran.out;
  };

  /** Whether the check lets it through; `broken`: something else is wrong with it. */
  async verdict(shop: Shop): Promise<"let through" | "refused" | "broken"> {
    const { diagnostics }: { diagnostics: Diag[] } = JSON.parse(await this.ask(textOf(shop)));
    const errors = diagnostics.filter((d) => d.severity === "error");
    if (errors.length === 0) return "let through";
    return errors.every((d) => d.code === "E-OPEN") ? "refused" : "broken";
  }

  /** The least shop that is still let through and red in the same way. One that is not when asked alone stays whole. */
  async least(shop: Shop, red: Red): Promise<{ shop: Shop; red: Red }> {
    let now = { shop, red };
    for (let isDone = false; !isDone; ) {
      isDone = true;
      for (const next of less(now.shop)) {
        const same = await again(this.ask, next, red);
        if (same === undefined || (await this.verdict(next)) !== "let through") continue;
        now = { shop: next, red: same };
        isDone = false;
        break;
      }
    }
    return now;
  }
}

const shown = ({ world, plan, kind, isByHand, whole, failed }: Red): string =>
  [
    `${kind}: ${(WORLDS[world] ?? []).join("; ")}`,
    `answers, x is lost: ${plan}${isByHand ? ", and then started by hand" : ""}`,
    "lost none:",
    ...whole.split("\n").map((l) => `  ${l}`),
    "lost these:",
    ...failed.split("\n").map((l) => `  ${l}`),
  ]
    .map((l) => `// ${l}`)
    .join("\n");

async function main(): Promise<number> {
  const { values } = parseArgs({
    options: {
      help: { type: "boolean", short: "h" },
      seed: { type: "string", default: "0" },
      programs: { type: "string", default: "1000" },
      only: { type: "string" },
      jobs: { type: "string", default: "4" },
      least: { type: "string", default: "0" },
      refused: { type: "boolean", default: false },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const told = countsOf({ ...values, only: values.only ?? "0" }, { seed: 0, programs: 1, only: 0, jobs: 1, least: 0 });
  if (typeof told === "string") {
    console.error(told);
    return 2;
  }
  const { seed } = told;
  const wants = values.refused ? "refused" : "let through";
  for (const dir of [WORK, FOUND]) mkdirSync(dir, { recursive: true });
  const asker = new Asker(await toolchain(new Tree()));
  const wanted = values.only === undefined ? Array.from({ length: told.programs }, (_, i) => i) : [told.only];
  const drawn = wanted.length;
  const counts = { "let through": 0, refused: 0, broken: 0 };
  const why = new Map<string, number>();
  const count = (of: string): void => {
    why.set(of, (why.get(of) ?? 0) + 1);
  };
  const known = new Map<Unclaimed, number[]>();
  const found: { index: number; text: string }[] = [];
  /** `compared`: the shops of which at least one run was held against another. */
  let [runs, compared] = [0, 0];
  const began = performance.now();
  const one = async (index: number): Promise<void> => {
    const shop = draw(new Rng(seed, index));
    if (values.only !== undefined) console.log(textOf(shop));
    const verdict = await asker.verdict(shop);
    counts[verdict]++;
    if (verdict !== wants) return;
    const said = await tried(asker.ask, shop);
    if ("broken" in said) throw new Error(`--seed ${seed} --only ${index}: ${said.broken}`);
    runs += said.asked;
    if (said.asked > 0) compared++;
    if (said.red === undefined) return count(said.asked === 0 ? "no run lost an answer and ended well" : "the same world");
    if (said.red.kind === "text") return count("only another text in a body");
    if (values.refused) return count(ANOTHER);
    let { shop: least, red } = await asker.least(shop, said.red);
    let kind = await unclaimed(asker.ask, least, red);
    if (kind === "beside" && (await asker.verdict(alone(least))) === "let through") {
      // Whatever else is wrong with it shows without the other run.
      const by = await tried(asker.ask, alone(least));
      if (!("broken" in by) && by.red !== undefined && by.red.kind !== "text") {
        ({ shop: least, red } = await asker.least(alone(least), by.red));
        kind = await unclaimed(asker.ask, least, red);
      }
    }
    if (kind !== undefined) {
      known.set(kind, [...(known.get(kind) ?? []), index]);
      return;
    }
    const text = `${textOf(least)}\n${shown(red)}\n`;
    writeFileSync(join(FOUND, `tries_${seed}_${index}.slg`), text);
    found.push({ index, text });
  };
  await Promise.all(
    Array.from({ length: told.jobs }, async () => {
      for (let index = wanted.shift(); index !== undefined; index = wanted.shift()) await one(index);
    }),
  );
  for (const { index, text } of found.sort((a, b) => a.index - b.index)) {
    console.log(`\n== another world, --seed ${seed} --only ${index} (tmp/hunt/found/tries_${seed}_${index}.slg)\n${text}`);
  }
  const asked = values.refused ? (why.get(ANOTHER) ?? 0) : compared;
  console.log(
    `${drawn} shops drawn: ${counts.refused} refused, ${counts.broken} broken by the drawing, ${counts["let through"]} let through`,
  );
  console.log(`of those ${wants} ${runs} runs that lost answers and ended well, each held against the run that lost none:`);
  for (const [of, n] of [...why].sort((a, b) => b[1] - a[1])) console.log(`  ${n} ${of}`);
  for (const [kind, those] of known) {
    const [name, look] = UNCLAIMED[kind];
    console.log(`  ${those.length} not claimed: ${name} (--only ${those.sort((a, b) => a - b).join(", ")})\n      to look at: ${look}`);
  }
  console.log(`  ${found.length} found (${((performance.now() - began) / 1000).toFixed(0)} s)`);
  if (asked < told.least)
    console.log(`${asked} ${values.refused ? "with another world" : "with a run to compare"}, fewer than ${told.least}`);
  return found.length === 0 && asked >= told.least ? 0 : 1;
}
process.exit(await main());
