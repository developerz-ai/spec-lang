// What a run of CI built is kept for the next one, 50 megabytes a job, and the next one keeps its own. This takes the older
// ones of a branch away. Else GitHub does at 10 gigabytes, the longest unread first: those are the green verdicts, which
// are only ever looked up by name. Usage, in GitHub Actions: bun scripts/gate/tidy.ts
export type Cache = { id: number; key: string; ref: string; created_at: string };

/** The caches of built sources on the ref that a newer one of the same job has followed. */
export function superseded(caches: Cache[], ref: string): Cache[] {
  const jobOf = ({ key }: Cache): string | undefined => /^(target-.+)-[0-9a-f]{20}$/.exec(key)?.[1];
  const newest = new Map<string, Cache>();
  const built = caches.filter((c) => c.ref === ref && jobOf(c) !== undefined);
  for (const c of built.toSorted((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at))) newest.set(jobOf(c) as string, c);
  return built.filter((c) => newest.get(jobOf(c) as string) !== c);
}

if (import.meta.main) {
  const { GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, GITHUB_REF: ref = "", GITHUB_API_URL: api } = process.env;
  const ask = async (path: string, method = "GET"): Promise<Response> => {
    const reply = await fetch(`${api}/repos/${repo}/actions/caches${path}`, { method, headers: { authorization: `Bearer ${token}` } });
    // Two runs may take the same one away.
    if (!reply.ok && !(method === "DELETE" && reply.status === 404)) throw new Error(`the caches API answered ${reply.status}`);
    return reply;
  };
  const caches: Cache[] = [];
  for (let page = 1; ; page++) {
    const query = new URLSearchParams({ key: "target-", ref, per_page: "100", page: String(page) });
    const { actions_caches } = (await (await ask(`?${query}`)).json()) as { actions_caches: Cache[] };
    caches.push(...actions_caches);
    if (actions_caches.length < 100) break;
  }
  const old = superseded(caches, ref);
  for (const { id } of old) await ask(`/${id}`, "DELETE");
  console.log(`${old.length} of ${caches.length} taken away`);
}
