// Draws of `Bytes`, and of them by their size: `Bytes[16]`.

import * as rt from "../../src/runtime/index.ts";
import type { Digits, Drawing } from "./seen.ts";

type Sized = rt.SizedType<Uint8Array>;

export const bytes: Drawing<"ints"> = {
  kind: "ints",
  draws: (type) => type instanceof rt.BytesType,
  number: () => undefined,
  fresh: (_, draw) => any(draw),
};

export const sizedBytes: Drawing<"ints"> = {
  kind: "ints",
  draws: (type) => type instanceof rt.SizedType && type.of === rt.bytes,
  number: () => undefined,
  base: (type) => (type as Sized).of,
  fresh: (type, draw) => sized(type as Sized, draw),
};

/** As many as a collection has items: all 0, all 255, or any. */
function any(draw: Digits): Uint8Array {
  const size = draw.count();
  const alike = [0, 255][draw.rng.below(8)];
  return Uint8Array.from({ length: size }, () => alike ?? draw.rng.below(256));
}

/** Bytes of a size that is drawn: cut, or they go on with one to eight others over and over. */
function sized({ of, least, most }: Sized, draw: Digits): Uint8Array {
  const drawn = draw.value(of) as Uint8Array;
  const size = draw.fitted(drawn.length, least, most);
  if (size <= drawn.length) return drawn.slice(0, size);
  const more = Uint8Array.from({ length: 1 + draw.rng.below(8) }, () => draw.rng.below(256));
  return Uint8Array.from({ length: size }, (_, i) => drawn[i] ?? more[(i - drawn.length) % more.length] ?? 0);
}
