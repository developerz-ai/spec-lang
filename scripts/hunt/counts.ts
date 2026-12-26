// The numbers that a hunt is told: one that asks nothing finds nothing, and that is no green one.

/** Those of `values` by their names, or what is wrong with one. `from`: the least that each may be. */
export function countsOf<K extends string>(values: Record<NoInfer<K>, string>, from: Record<K, number>): Record<K, number> | string {
  const out = {} as Record<K, number>;
  for (const [name, least] of Object.entries(from) as [K, number][]) {
    const n = /^\d+$/.test(values[name]) ? Number(values[name]) : Number.NaN;
    if (!(n >= least)) return `--${name} ${values[name]}: a whole number from ${least} on is wanted`;
    out[name] = n;
  }
  return out;
}
