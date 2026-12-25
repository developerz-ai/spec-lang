// How much a check asked. One that had nothing to ask is green whatever is wrong, so it is red instead.

/** Says how many of `what` a check asked: words in the plural that are the same in every run. None is no answer, and throws. */
export function asked(n: number, what: string): void {
  if (!(n > 0)) throw new Error(`nothing asked: there were no ${what}`);
  console.log(`asked: ${n} ${what}`);
}
