// CI's first job: which legs this commit has to run, in which jobs, and whether a toolchain has to be built for them.
// It reads the same table and the same hashes as bin/check, and asks the Actions cache which of them are already green.
// Prints lines for $GITHUB_OUTPUT. Usage: bun scripts/gate/scope.ts [--all]
//
// It fails closed: when the cache cannot be read, nothing counts as green and every leg runs.
import { Tree } from "./inputs.ts";
import { LEGS, type Leg, parts } from "./legs.ts";
import { greenKey, keptIn } from "./verdicts.ts";

export type Scope = { compiler: string; build: boolean; now: Job[]; after: Job[]; skipped: string[] };
/** One matrix entry: legs that one runner runs one after the other (`a b`), and all their tools as `,x,y,` for `contains`. */
export type Job = { name: string; tools: string };

/**
 * Setting a runner up takes about 15 seconds, and only so many run at once: short legs share one, up to this many
 * seconds together. Legs that waited for the toolchain are nearer to the end, so they get less.
 */
const TOGETHER = { now: 60, after: 40 };

export const compilerKey = (hash: string): string => `spec-lang-${hash}`;

/** Short legs in one job, the longest first into the first job with room for them; a leg that fills one is alone. */
export function pack(legs: Leg[], seconds: number): Job[] {
  const jobs: { legs: Leg[]; left: number }[] = [];
  for (const leg of legs.toSorted((a, b) => b.seconds - a.seconds)) {
    const job = jobs.find((j) => j.left >= leg.seconds);
    if (job) {
      job.legs.push(leg);
      job.left -= leg.seconds;
    } else jobs.push({ legs: [leg], left: seconds - leg.seconds });
  }
  return jobs.map(({ legs }) => ({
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
  return {
    compiler,
    build: after.length > 0 && !cached.has(compiler),
    now: pack(now, TOGETHER.now),
    after: pack(after, TOGETHER.after),
    skipped: [...known, ...open.filter(isGreen)].map((l) => l.name),
  };
}

type Cache = { key: string; ref: string };

/** Cache keys readable from this run: main's, and this pull request's own. GitHub scopes them the same way. */
async function cachedKeys(): Promise<Set<string>> {
  const { GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, GITHUB_REF: ref, GITHUB_API_URL: api } = process.env;
  if (!repo || !token || !ref) throw new Error("not in GitHub Actions: GITHUB_REPOSITORY, GITHUB_TOKEN and GITHUB_REF are unset");
  const keys = new Set<string>();
  for (const from of new Set(["refs/heads/main", ref])) {
    for (const prefix of ["green-", "spec-lang-"]) {
      for (let page = 1; ; page++) {
        const query = new URLSearchParams({ key: prefix, ref: from, per_page: "100", page: String(page) });
        const reply = await fetch(`${api}/repos/${repo}/actions/caches?${query}`, { headers: { authorization: `Bearer ${token}` } });
        if (!reply.ok) throw new Error(`the caches API answered ${reply.status}`);
        const { actions_caches: caches } = (await reply.json()) as { actions_caches: Cache[] };
        for (const c of caches) keys.add(c.key);
        if (caches.length < 100) break;
      }
    }
  }
  return keys;
}

if (import.meta.main) {
  let cached = new Set<string>();
  if (!process.argv.includes("--all")) {
    try {
      cached = await cachedKeys();
    } catch (e) {
      console.error(`scope: ${(e as Error).message}; running every leg`);
    }
  }
  const s = scope(new Tree(), cached);
  console.log(`compiler=${s.compiler}`);
  console.log(`build=${s.build}`);
  console.log(`now=${JSON.stringify(s.now)}`);
  console.log(`after=${JSON.stringify(s.after)}`);
  console.error(`unchanged since green: ${s.skipped.join(", ") || "none"}`);
  console.error(`to run, a job each: ${[...s.now, ...s.after].map((j) => j.name).join(", ") || "none"}`);
}
