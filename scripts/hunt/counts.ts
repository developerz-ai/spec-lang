// The numbers that a hunt is told: one that asks nothing finds nothing, and that is no green one.

/** More than any hunt asks for; only a seed may be any number. */
const MOST = 1_000_000;

/** Those of `values` by their names, or what is wrong with one. `from`: the least that each may be. */
export function countsOf<K extends string>(values: Record<NoInfer<K>, string>, from: Record<K, number>): Record<K, number> | string {
  const out = {} as Record<K, number>;
  for (const [name, least] of Object.entries(from) as [K, number][]) {
    const n = /^\d+$/.test(values[name]) ? Number(values[name]) : Number.NaN;
    const most = name === "seed" ? Number.MAX_SAFE_INTEGER : MOST;
    if (!(n >= least && n <= most)) return `--${name} ${values[name].slice(0, 20)}: a whole number from ${least} to ${most} is wanted`;
    out[name] = n;
  }
  return out;
}
