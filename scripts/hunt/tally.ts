// How much a hunt stands for: a run without findings says nothing about a side that was asked little or did not answer.

/**
 * Of the programs a side was asked about: `silent` got no answer. Of those that got one, `rare` have a write behind a rare
 * condition, and in `met` the call that meets the condition breaks a claim, so there is something false to prove.
 */
export type Count = { asked: number; silent: number; rare: number; met: number };

export class Tally {
  /** Of each side, the programs it was asked about by their numbers, and whether it answered. */
  private readonly sides = new Map<string, Map<number, boolean>>();
  /** The programs with a write behind a rare condition, and whether the call that meets it breaks a claim. */
  private readonly rare = new Map<number, boolean>();

  /** One program may be asked about twice, with other names: one answer is enough. */
  asked(side: string, program: number, isSilent = false): void {
    const its = this.sides.get(side) ?? new Map<number, boolean>();
    its.set(program, its.get(program) === true || !isSilent);
    this.sides.set(side, its);
  }

  wrote(program: number, isMet: boolean): void {
    this.rare.set(program, this.rare.get(program) === true || isMet);
  }

  counts(): Record<string, Count> {
    const count = (its: Map<number, boolean>): Count => {
      const heard = [...its].filter(([, answered]) => answered).map(([program]) => program);
      const rare = heard.filter((program) => this.rare.has(program));
      return { asked: its.size, silent: its.size - heard.length, rare: rare.length, met: rare.filter((p) => this.rare.get(p)).length };
    };
    return Object.fromEntries([...this.sides].map(([side, its]) => [side, count(its)]));
  }
}

/** The counts in one line. */
export function inWords(counts: Record<string, Count>): string {
  const one = ([side, { asked, silent, rare, met }]: [string, Count]): string =>
    `${side} ${asked}${silent > 0 ? ` (${silent} without an answer)` : ""}, ${rare} with a rare write, ${met} of them against a claim`;
  return Object.entries(counts).map(one).join("; ");
}
