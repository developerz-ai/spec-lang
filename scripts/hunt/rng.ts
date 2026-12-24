// Chance from a seed: the same numbers on every machine.

export class Rng {
  private state: number;

  constructor(...seed: number[]) {
    this.state = seed.reduce((h, n) => Math.imul(h ^ (n + 0x9e3779b9), 0x85ebca6b) ^ (h >>> 13), 0x2545f491);
  }

  /** A number in 0..<1 (mulberry32). */
  next(): number {
    this.state = (this.state + 0x6d2b79f5) | 0;
    let t = Math.imul(this.state ^ (this.state >>> 15), 1 | this.state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  /** A whole number in lo..=hi. */
  int(lo: number, hi: number): number {
    return lo + Math.floor(this.next() * (hi - lo + 1));
  }

  chance(p: number): boolean {
    return this.next() < p;
  }

  one<T>(from: readonly T[]): T {
    const x = from[this.int(0, from.length - 1)];
    if (x === undefined) throw new Error("nothing to choose from");
    return x;
  }

  /** One of the choices, each as likely as its weight says. */
  weighted<T>(from: readonly (readonly [number, T])[]): T {
    let left = this.next() * from.reduce((n, [w]) => n + w, 0);
    for (const [w, x] of from) {
      left -= w;
      if (left < 0) return x;
    }
    return this.one(from)[1];
  }

  many<T>(lo: number, hi: number, make: (i: number) => T): T[] {
    return Array.from({ length: this.int(lo, hi) }, (_, i) => make(i));
  }
}
