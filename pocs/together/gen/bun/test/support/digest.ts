// What a passing check saw, as one number, so that two implementations of a program agree on values and not only on
// verdicts: FNV-1a, 64 bits, over lines of text. `scripts/corpus/README.md` says which lines a check gives.

const encoder = new TextEncoder();

/** FNV-1a, its 64 bits kept as two 32-bit halves. */
export class Digest {
  private high = 0xcbf29ce4;
  private low = 0x84222325;

  /** Adds the line's UTF-8 bytes and a line feed. */
  line(text: string): void {
    for (const b of encoder.encode(text)) this.byte(b);
    this.byte(0x0a);
  }

  /** `(h ^ b) * 0x100000001b3`, modulo 2^64: the prime is `2^40 + 0x1b3`. */
  private byte(b: number): void {
    const low = (this.low ^ b) >>> 0;
    const product = low * 0x1b3;
    this.high = (this.high * 0x1b3 + Math.floor(product / 0x100000000) + low * 0x100) % 0x100000000;
    this.low = product % 0x100000000;
  }

  /** Sixteen hexadecimal digits. */
  hex(): string {
    return [this.high, this.low].map((half) => half.toString(16).padStart(8, "0")).join("");
  }
}

/** Where the check being run writes its lines; undefined when nobody asks for them. */
let current: Digest | undefined;

/** A line of the check being run. */
export function record(line: () => string): void {
  current?.line(line());
}

/** Runs `f`, the lines it records going to `digest`, or nowhere. */
export function recording<T>(digest: Digest | undefined, f: () => T): T {
  const outer = current;
  current = digest;
  try {
    return f();
  } finally {
    current = outer;
  }
}
