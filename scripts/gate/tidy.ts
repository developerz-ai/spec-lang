// What a run of CI built is kept for the next one, 50 megabytes a job, and the next one keeps its own. This takes the older
// ones of a branch away, and the toolchains that tries have left. Else GitHub does at 10 gigabytes, the longest unread
// first: those are the green verdicts, which are only ever looked up by name. Usage, in GitHub Actions: bun scripts/gate/tidy.ts
export type Cache = { id: number; key: string; ref: string; created_at: string };

/** The caches of built sources on the ref that a newer one of the same job has followed. */
export function superseded(caches: Cache[], ref: string): Cache[] {
  const jobOf = ({ key }: Cache): string | undefined => /^(target-.+)-[0-9a-f]{20}$/.exec(key)?.[1];
  const newest = new Map<string, Cache>();
  const built = caches.filter((c) => c.ref === ref && jobOf(c) !== undefined);
  for (const c of built.toSorted((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at))) newest.set(jobOf(c) as string, c);
  return built.filter((c) => newest.get(jobOf(c) as string) !== c);
}

/** So long, two hours, a try may still hand its toolchain from one job to the next: four times what a job may take. */
const TRY_MS = 2 * 60 * 60 * 1000;
/** A run has a thousand questions an hour, with all others of the repository. */
const AT_ONCE = 100;

/**
 * The toolchains of tries that are over, the oldest first. No other ref may restore them, 22 megabytes each: on 2026-12-25
 * they held 4.6 of the 10 gigabytes. A try whose branch is there keeps its own, however old: a name like `try/queue` comes
 * again, and its run goes by what it finds.
 */
export const left = (caches: Cache[], branches: Set<string>, now: number): Cache[] =>
  caches
    .filter((c) => c.ref.startsWith("refs/heads/try/") && c.key.startsWith("spec-lang-") && !branches.has(c.ref))
    .filter((c) => now - Date.parse(c.created_at) > TRY_MS)
    .toSorted((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at))
    .slice(0, AT_ONCE);

if (import.meta.main) {
  const { GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, GITHUB_REF: ref = "", GITHUB_API_URL: api } = process.env;
  const ask = async (path: string, method = "GET"): Promise<Response> => {
    const reply = await fetch(`${api}/repos/${repo}/${path}`, { method, headers: { authorization: `Bearer ${token}` } });
    // Two runs may take the same one away.
    if (!reply.ok && !(method === "DELETE" && reply.status === 404)) throw new Error(`GitHub answered ${reply.status} to ${path}`);
    return reply;
  };
  const all = async (what: Record<string, string>): Promise<Cache[]> => {
    const caches: Cache[] = [];
    for (let page = 1; ; page++) {
      const query = new URLSearchParams({ ...what, per_page: "100", page: String(page) });
      const { actions_caches } = (await (await ask(`actions/caches?${query}`)).json()) as { actions_caches: Cache[] };
      caches.push(...actions_caches);
      if (actions_caches.length < 100) return caches;
    }
  };
  const caches = [...(await all({ key: "target-", ref })), ...(await all({ key: "spec-lang-" }))];
  // Asked after the caches: a try that has come in between is among them.
  const tries = (await (await ask("git/matching-refs/heads/try/")).json()) as { ref: string }[];
  const old = [...superseded(caches, ref), ...left(caches, new Set(tries.map((t) => t.ref)), Date.now())];
  for (const { id } of old) await ask(`actions/caches/${id}`, "DELETE");
  console.log(`${old.length} of ${caches.length} taken away`);
}
