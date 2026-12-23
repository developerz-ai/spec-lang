// Draws of addresses, each in its normal form.

import * as rt from "../../src/runtime/index.ts";
import type { Digits, Drawing } from "./seen.ts";

export const urls: Drawing<"ints"> = {
  kind: "ints",
  draws: (type) => type instanceof rt.UrlType,
  number: () => undefined,
  fresh: (_, draw) => url(draw),
};

/** One that the check mentions, or one made of parts that are easily taken for others. */
function url({ rng, mentions }: Digits): string {
  const mentioned = rng.below(16) < 5 ? rng.pick(mentions.urls ?? []) : undefined;
  if (mentioned !== undefined) return mentioned;
  return PARTS.map(([odds, some]) => (odds === 1 || rng.chance(1, odds) ? rng.pick(some) : "")).join("");
}

/** Scheme, user, host, port, path, query and fragment: how rarely each is there, and what it is one of. */
const PARTS: readonly (readonly [number, readonly string[]])[] = [
  [1, ["https://", "https://", "https://", "http://", "wss://", "postgres://"]],
  [8, ["ada@", "ada:pw@"]],
  [1, ["a.example", "b.example", "www.a.example", "localhost", "127.0.0.1", "10.0.0.1", "[::1]", "[2001:db8::1]"]],
  [4, [":1", ":8080", ":8443", ":65535"]],
  [1, ["/", "/", "/a", "/a/b", "/a/", "/a%20b", "//a", "/a@b:1"]],
  [4, ["?a=1", "?a=1&b=%26", "?", "?a=/?@:"]],
  [8, ["#a", "#", "#a?b/c", "#a#b"]],
];
