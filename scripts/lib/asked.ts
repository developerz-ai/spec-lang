// How much a check asked. One that had nothing to ask is green whatever is wrong, so it is red instead.

/**
 * Says how many of `what` a check asked: words in the plural that are the same in every run. None is no answer, and throws.
 * `all`: how many there are where this is one part of them. The gate holds that number (scripts/gate/numbers.ts).
 */
export function asked(n: number, what: string, all = n): void {
  if (!(n > 0)) throw new Error(`nothing asked: there were no ${what}`);
  console.log(`asked: ${all} ${what}${all === n ? "" : `, ${n} of them here`}`);
}
