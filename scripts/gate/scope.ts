// CI's first job: which legs this commit has to run, and whether a toolchain has to be built for them.
// It reads the same table and the same hashes as bin/check, and asks the Actions cache which of them are already green.
// Prints lines for $GITHUB_OUTPUT. Usage: bun scripts/gate/scope.ts [--all]
//
// It fails closed: when the cache cannot be read, nothing counts as green and every leg runs.
import { Tree } from "./inputs.ts";
import { LEGS, type Leg } from "./legs.ts";
import { greenKey } from "./verdicts.ts";

export type Scope = { compiler: string; build: boolean; now: Entry[]; after: Entry[]; skipped: string[] };
/** One matrix entry: the leg, the key that will record its verdict, and its tools as `,a,b,` for `contains`. */
export type Entry = { name: string; key: string; tools: string };

export const compilerKey = (hash: string): string => `spec-lang-${hash}`;

/** `cached` holds the cache keys this run may read. */
export function scope(tree: Pick<Tree, "leg" | "compiler">, cached: Set<string>, legs: Leg[] = LEGS): Scope {
  const entries = legs.map((leg) => ({ leg, key: greenKey(leg.name, tree.leg(leg)) }));
  const due = entries.filter((e) => !cached.has(e.key));
  const entry = (e: { leg: Leg; key: string }): Entry => ({ name: e.leg.name, key: e.key, tools: `,${e.leg.tools.join(",")},` });
  const needsCompiler = due.filter((e) => e.leg.tools.includes("compiler"));
  const compiler = compilerKey(tree.compiler());
  return {
    compiler,
    build: needsCompiler.length > 0 && !cached.has(compiler),
    now: due.filter((e) => !e.leg.tools.includes("compiler")).map(entry),
    after: needsCompiler.map(entry),
    skipped: entries.filter((e) => cached.has(e.key)).map((e) => e.leg.name),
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
  console.error(`to run: ${[...s.now, ...s.after].map((e) => e.name).join(", ") || "none"}`);
}
