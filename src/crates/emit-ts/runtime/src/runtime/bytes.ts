// The spec-lang runtime of the TypeScript printer: `Bytes`, a `Uint8Array` nothing writes to.

import { fail, missing, stop } from "./failure.ts";
import type { Int } from "./int.ts";
import { Type } from "./types.ts";

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

export class BytesType extends Type<Uint8Array> {
  readonly key = "Bytes";
  /** Byte by byte; a prefix comes first. */
  compare(a: Uint8Array, b: Uint8Array): number {
    return Buffer.compare(a, b);
  }
  show(v: Uint8Array): string {
    return `b"${Array.from(v, escaped).join("")}"`;
  }
}

const ESCAPES: Readonly<Record<string, string>> = { '"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t" };

function escaped(byte: number): string {
  const char = String.fromCharCode(byte);
  const plain = byte >= 0x20 && byte < 0x7f;
  return ESCAPES[char] ?? (plain ? char : `\\x${byte.toString(16).padStart(2, "0")}`);
}

export const bytes = new BytesType();

/** The bytes whose characters, all below 256, `chars` holds. */
export function byteString(chars: string): Uint8Array {
  return Uint8Array.from(chars, (c) => c.charCodeAt(0));
}

/** The UTF-8 of a Text. */
export function utf8(t: string): Uint8Array {
  return encoder.encode(t);
}

/** The Text that has this UTF-8; anything else fails `NotText`. */
export function decodeText(b: Uint8Array): string {
  try {
    return decoder.decode(b);
  } catch {
    return fail("NotText");
  }
}

/** The byte at `i`; outside fails `Missing`. */
export function byteAt(b: Uint8Array, i: Int): Int {
  return i >= 0n && i < BigInt(b.length) ? BigInt(b[Number(i)] as number) : missing();
}

/** A count from 0 to `most`: a negative one is 0. */
function count(n: Int, most: number): number {
  return n <= 0n ? 0 : n > BigInt(most) ? most : Number(n);
}

/** The first `n` bytes. */
export function takeBytes(b: Uint8Array, n: Int): Uint8Array {
  return b.subarray(0, count(n, b.length));
}

/** All but the first `n` bytes. */
export function dropBytes(b: Uint8Array, n: Int): Uint8Array {
  return b.subarray(count(n, b.length));
}

export function concatBytes(a: Uint8Array, b: Uint8Array): Uint8Array {
  const both = new Uint8Array(a.length + b.length);
  both.set(a);
  both.set(b, a.length);
  return both;
}

export function byteList(b: Uint8Array): readonly Int[] {
  return Array.from(b, BigInt);
}

export function bytesOf(items: readonly Int[]): Uint8Array {
  if (items.some((n) => n < 0n || n > 255n)) stop("E-CLAIM", "a byte is a number from 0 to 255");
  return Uint8Array.from(items, Number);
}

/** The low `8 * size` bits of a number, the lowest byte first when `little`. */
export function bytesOfInt(n: Int, size: number, little: boolean): Uint8Array {
  const out = Uint8Array.from({ length: size }, (_, i) => Number(BigInt.asUintN(8, n >> BigInt(8 * i))));
  return little ? out : out.reverse();
}

/** The number at most 8 bytes are. */
export function intOfBytes(b: Uint8Array, little: boolean, signed: boolean): Int {
  if (b.length > 8) stop("E-CLAIM", "a number of more than 8 bytes");
  const high = little ? b.toReversed() : b;
  const size = high.reduce((n, byte) => (n << 8n) | BigInt(byte), 0n);
  return signed ? BigInt.asIntN(8 * b.length, size) : size;
}
