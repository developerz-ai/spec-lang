// CI's first question: which legs this commit has to run, in which jobs, and whether a toolchain has to be built for them.
// It reads the same table and the same hashes as bin/check, and asks the Actions cache which of them are already green.
// Prints lines for $GITHUB_OUTPUT. Usage: bun scripts/gate/scope.ts [leg|area]... [--all] [--verdicts=<ref>]
//
// It fails closed: when the cache cannot be read, nothing counts as green and every leg runs.
import { parseArgs } from "node:util";
import { Tree, wholeOf } from "./inputs.ts";
import { LEGS, type Leg, parts, select } from "./legs.ts";
import { readable } from "./numbers.ts";
import { greenKey, keptIn } from "./verdicts.ts";

/** `here`: legs that the first job runs itself, and then there are no others. */
export type Scope = { compiler: string; build: boolean; here: string; now: Job[]; after: Job[]; skipped: string[] };
/** One matrix entry: legs that one runner runs one after the other (`a b`), and all their tools as `,x,y,` for `contains`. */
export type Job = { name: string; tools: string };

/**
 * Setting a runner up takes about 15 seconds, and only so many run at once: short legs share one, up to this many
 * seconds together. Legs that waited for the toolchain are nearer to the end, so they get less.
 */
const TOGETHER = { now: 45, after: 40 };
/** A change of prose asks a few legs that need no tool: no second runner is set up for so many seconds. */
const HERE = 25;

export const compilerKey = (hash: string): string => `spec-lang-${hash}`;

/**
 * The parts of one number of the judge's languages, whose programs are the same: the engine and the LIR evaluator are asked
 * once for all of them, by the first, and theirs is most of the time. Nothing for another leg.
 */
export const judges = (name: string): string | undefined => /^corpus-\w+\.(\d+of\d+)$/.exec(name)?.[1];

/** What a part of the judge takes when most of its programs are printed anew: 74 to 236 seconds, on 2026-12-25. */
const PART = 140;

/**
 * Short legs in one job, the longest first into the first job with room for them; a leg that fills one is alone. The judge's
 * have a job for each part, whatever their time: the answers of earlier runs are kept by the part (.github/actions/leg).
 * The longest job comes first: a try gets ten machines at once, and one that starts last is what everybody waits for.
 */
export function pack(legs: Leg[], seconds: number): Job[] {
  const jobs: { legs: Leg[]; left: number }[] = [];
  const byPart = Map.groupBy(legs, (leg) => judges(leg.name));
  for (const leg of (byPart.get(undefined) ?? []).toSorted((a, b) => b.seconds - a.seconds)) {
    const job = jobs.find((j) => j.left >= leg.seconds);
    if (job) {
      job.legs.push(leg);
      job.left -= leg.seconds;
    } else jobs.push({ legs: [leg], left: seconds - leg.seconds });
  }
  byPart.delete(undefined);
  const all = [
    ...jobs.map(({ legs }) => ({ legs, takes: legs.reduce((sum, l) => sum + l.seconds, 0) })),
    ...[...byPart.values()].map((legs) => ({ legs, takes: PART })),
  ].sort((a, b) => b.takes - a.takes);
  return all.map(({ legs }) => ({
    name: legs.map((l) => l.name).join(" "),
    tools: `,${[...new Set(legs.flatMap((l) => l.tools))].join(",")},`,
  }));
}

/** `cached` holds the cache keys this run may read. */
export function scope(tree: Pick<Tree, "leg" | "compiler">, cached: Set<string>, legs: Leg[] = LEGS): Scope {
  const green = new Set([...cached].flatMap(keptIn));
  const isGreen = (leg: Leg) => green.has(greenKey(leg.name, tree.leg(leg)));
  // Green whole is green in every part.
  const [known, open] = [legs.filter(isGreen), legs.filter((l) => !isGreen(l)).flatMap(parts)];
  const due = open.filter((l) => !isGreen(l));
  const [after, now] = [due.filter((l) => l.tools.includes("compiler")), due.filter((l) => !l.tools.includes("compiler"))];
  const compiler = compilerKey(tree.compiler());
  const skipped = [...known, ...open.filter(isGreen)].map((l) => l.name);
  if (due.every((l) => l.tools.length === 0) && due.reduce((sum, l) => sum + l.seconds, 0) <= HERE)
    return { compiler, build: false, here: due.map((l) => l.name).join(" "), now: [], after: [], skipped };
  return {
    compiler,
    here: "",
    build: after.length > 0 && !cached.has(compiler),
    now: pack(now, TOGETHER.now),
    after: pack(after, TOGETHER.after),
    skipped,
  };
}

/**
 * Whether a run on `own` may go by a cache that was made on `ref`. What it restores: main's and its own, as GitHub has it.
 * A verdict is read from the key alone, so a try, on which nothing depends, also takes those of other tries and of the
 * branch its work stands on.
 */
export function counts(key: string, ref: string, own: string, verdicts: string): boolean {
  if (ref === "refs/heads/main" || ref === own) return true;
  return own.startsWith(TRY) && key.startsWith("green-") && (ref.startsWith(TRY) || ref === verdicts);
}
const TRY = "refs/heads/try/";

/** So many pages of 100 are read at most, the newest first: of other tries that is a few hours, of one ref all there is. */
const PAGES = 12;

/**
 * The keys a run may go by. Main's, its own and those of `verdicts` are asked for by the ref: among the newest of all refs a
 * few hours of tries leave none of main's, and then every pull request ran every leg.
 */
export async function cachedKeys(verdicts: string, env: Record<string, string | undefined> = process.env): Promise<Set<string>> {
  const { GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, GITHUB_REF: own, GITHUB_API_URL: api } = env;
  if (!repo || !token || !own) throw new Error("not in GitHub Actions: GITHUB_REPOSITORY, GITHUB_TOKEN and GITHUB_REF are unset");
  type Cache = { key: string; ref: string };
  const page = async (prefix: string, page: number, of: { ref?: string } = {}): Promise<Cache[]> => {
    const query = new URLSearchParams({ key: prefix, sort: "created_at", direction: "desc", per_page: "100", page: String(page), ...of });
    const reply = await fetch(`${api}/repos/${repo}/actions/caches?${query}`, { headers: { authorization: `Bearer ${token}` } });
    if (!reply.ok) throw new Error(`the caches API answered ${reply.status}`);
    return ((await reply.json()) as { actions_caches: Cache[] }).actions_caches;
  };
  const whole = async (prefix: string, ref: string): Promise<Cache[]> => {
    const all: Cache[] = [];
    for (let n = 1; n <= PAGES && all.length === (n - 1) * 100; n++) all.push(...(await page(prefix, n, { ref })));
    return all;
  };
  const refs = new Set(["refs/heads/main", own, verdicts].filter(Boolean));
  const ofRefs = [...refs].flatMap((ref) => [whole("spec-lang-", ref), whole("green-", ref)]);
  const ofTries = own.startsWith(TRY) ? Array.from({ length: PAGES }, (_, i) => page("green-", i + 1)) : [];
  const caches = (await Promise.all([...ofRefs, ...ofTries])).flat();
  return new Set(caches.filter(({ key, ref }) => counts(key, ref, own, verdicts)).map(({ key }) => key));
}

async function main(): Promise<void> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { all: { type: "boolean" }, verdicts: { type: "string", default: "" } },
  });
  const legs = select(positionals);
  readable(LEGS.map(wholeOf));
  let cached = new Set<string>();
  if (!values.all) {
    try {
      cached = await cachedKeys(values.verdicts);
    } catch (e) {
      console.error(`scope: ${(e as Error).message}; running every leg`);
    }
  }
  const s = scope(new Tree(), cached, legs);
  console.log(`compiler=${s.compiler}`);
  console.log(`build=${s.build}`);
  console.log(`here=${s.here}`);
  console.log(`now=${JSON.stringify(s.now)}`);
  console.log(`after=${JSON.stringify(s.after)}`);
  console.log(`trusted=${s.skipped.join(" ")}`);
  console.error(`unchanged since green: ${s.skipped.join(", ") || "none"}`);
  if (s.here) console.error(`to run, in this job: ${s.here}`);
  else console.error(`to run, a job each: ${[...s.now, ...s.after].map((j) => j.name).join(", ") || "none"}`);
}

if (import.meta.main) {
  try {
    await main();
  } catch (e) {
    console.error(`scope: ${(e as Error).message}`);
    process.exit(1);
  }
}
