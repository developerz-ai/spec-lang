// How much a hunt stands for: a run without findings says nothing about a side that was asked little or did not answer.

/**
 * Of the programs a side was asked about: `silent` got no answer. Of those that got one, `rare` have a write behind a rare
 * condition, and in `met` the call that meets the condition breaks a claim, so there is something false to prove.
 */
export type Count = { asked: number; silent: number; rare: number; met: number };

/** A claim of a `fn` over rows that are somebody's: what `prove` says of it, and a call for whoever reads a part of them. */
export type Partly = { claim: string; isProven: boolean; isBroken: boolean };

export class Tally {
  /** Of each side, the programs it was asked about by their numbers, and whether it answered. */
  private readonly sides = new Map<string, Map<number, boolean>>();
  /** The programs with a write behind a rare condition, and whether the call that meets it breaks a claim. */
  private readonly rare = new Map<number, boolean>();
  private readonly claims = new Map<number, Partly[]>();
  private readonly refusals = new Set<number>();

  /** One program may be asked about twice, with other names: one answer is enough. */
  asked(side: string, program: number, isSilent = false): void {
    const its = this.sides.get(side) ?? new Map<number, boolean>();
    its.set(program, its.get(program) === true || !isSilent);
    this.sides.set(side, its);
  }

  wrote(program: number, isMet: boolean): void {
    this.rare.set(program, this.rare.get(program) === true || isMet);
  }

  /** What `prove` said of the claims of one program that a call for a part of the rows was made for. */
  partly(program: number, claims: Partly[]): void {
    if (claims.length > 0) this.claims.set(program, claims);
  }

  /** `prove` held a write that was refused to the caller against the claim that the row is there. */
  refused(program: number): void {
    this.refusals.add(program);
  }

  /** How shy `prove` is of rows that not everybody reads: of the claims that no call breaks it could prove all. */
  ofRows(): { programs: number; claims: number; broken: number; proven: number; refused: number } {
    const all = [...this.claims.values()].flat();
    const count = (is: (c: Partly) => boolean) => all.filter(is).length;
    const [broken, proven] = [count((c) => c.isBroken), count((c) => c.isProven)];
    return { programs: this.claims.size, claims: all.length, broken, proven, refused: this.refusals.size };
  }

  /** The programs a side gave an answer about. */
  heard(side: string): Set<number> {
    return new Set([...(this.sides.get(side) ?? [])].filter(([, answered]) => answered).map(([program]) => program));
  }

  counts(): Record<string, Count> {
    const count = (side: string, its: Map<number, boolean>): Count => {
      const heard = [...this.heard(side)];
      const rare = heard.filter((program) => this.rare.has(program));
      return { asked: its.size, silent: its.size - heard.length, rare: rare.length, met: rare.filter((p) => this.rare.get(p)).length };
    };
    return Object.fromEntries([...this.sides].map(([side, its]) => [side, count(side, its)]));
  }
}

/** How many answers a side has to give at least, by its name. */
export type Least = Record<string, number>;

/** What a run names: the sides it leaves out, the printers it asks, how many texts, and whether it is of one program. */
type Named = { without: string[]; targets: string[]; texts: number; isOne: boolean };

/**
 * One answer of each side that a run names, and more where `more` says so, `engine=2400`: whoever was asked nothing found
 * nothing. Of one program `prove` may have nothing to say. None when `more` names a side that is not asked.
 */
export function leastOf({ without, targets, texts, isOne }: Named, more: string[]): Least | undefined {
  const always = ["engine", "lir", ...(isOne ? [] : ["prove"])].filter((side) => !without.includes(side));
  const least = new Map([...always, ...targets, ...(texts > 0 ? ["texts"] : [])].map((side) => [side, 1]));
  for (const text of more) {
    const [, side = "", needed] = /^(\w+)=([1-9]\d*)$/.exec(text) ?? [];
    if (!least.has(side)) return undefined;
    least.set(side, Number(needed));
  }
  return Object.fromEntries(least);
}

/** The sides that gave fewer answers than a run needs of them, each in words. One that nobody asked has no count. */
export function quiet(counts: Record<string, Pick<Count, "asked" | "silent">>, least: Least): string[] {
  return Object.entries(least).flatMap(([side, needed]) => {
    const { asked, silent } = counts[side] ?? { asked: 0, silent: 0 };
    return asked - silent < needed
      ? [`${side} was asked ${asked} times and answered ${asked - silent}, at least ${needed} are needed`]
      : [];
  });
}

/** The counts in one line. */
export function inWords(counts: Record<string, Count>): string {
  const one = ([side, { asked, silent, rare, met }]: [string, Count]): string =>
    `${side} ${asked}${silent > 0 ? ` (${silent} without an answer)` : ""}, ${rare} with a rare write, ${met} of them against a claim`;
  return Object.entries(counts).map(one).join("; ");
}
