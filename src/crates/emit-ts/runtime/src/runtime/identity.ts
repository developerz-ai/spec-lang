// The spec-lang runtime of the TypeScript printer: values that stand for something else: `Id[T]`, `Url`, `Token`.

import type { Int } from "./int.ts";
import { compareText, quote } from "./text.ts";
import { once, TextType, Type, WholeType } from "./types.ts";
import { none, type Option, some } from "./values.ts";

export class IdType extends WholeType {
  readonly key: string;
  constructor(
    /** What it is the id of. */
    readonly of: string,
  ) {
    super();
    this.key = `Id[${of}]`;
  }
  show(v: Int): string {
    return `Id(${v})`;
  }
}

export function id(of: string): IdType {
  return once(`Id[${of}]`, () => new IdType(of));
}

/**
 * An address: a text in the normal form of the URL standard, which whoever makes one has seen to. Equal ones are one
 * text, and each part only has to be cut out of it. It is no `TextType`, so nobody takes any text for one.
 */
export class UrlType extends Type<string> {
  readonly key = "Url";
  compare(a: string, b: string): number {
    return Math.sign(compareText(a, b));
  }
  show(v: string): string {
    return `url${quote(v)}`;
  }
  scheme(v: string): string {
    return parted(v, ":")[0];
  }
  /** `[::1]` with its brackets. */
  host(v: string): string {
    return place(v)[0];
  }
  port(v: string): Option<Int> {
    const port = place(v)[1];
    return port === undefined ? none : some(BigInt(port));
  }
  /** Nothing where nothing follows the host. */
  path(v: string): string {
    const rest = behindScheme(v);
    return rest.slice(parted(rest, "/")[0].length);
  }
  query(v: string): Option<string> {
    return option(parted(parted(v, "#")[0], "?")[1]);
  }
  fragment(v: string): Option<string> {
    return option(parted(v, "#")[1]);
  }
}

/** `a` and `b` of `a?b`. */
function parted(text: string, at: string): [string, string | undefined] {
  const i = text.indexOf(at);
  return i < 0 ? [text, undefined] : [text.slice(0, i), text.slice(i + 1)];
}

function option(part: string | undefined): Option<string> {
  return part === undefined ? none : some(part);
}

/** `ada@a.example:81/b` of `https://ada@a.example:81/b?c#d`. */
function behindScheme(v: string): string {
  const before = parted(parted(v, "#")[0], "?")[0];
  return before.slice(before.indexOf("://") + 3);
}

/** The host, and the port as it is written. */
function place(v: string): [string, string | undefined] {
  const both = parted(behindScheme(v), "/")[0];
  const hostAndPort = both.slice(both.lastIndexOf("@") + 1);
  const colon = hostAndPort.lastIndexOf(":");
  // The colons of `[::1]` are its own.
  if (colon < 0 || hostAndPort.endsWith("]")) return [hostAndPort, undefined];
  return [hostAndPort.slice(0, colon), hostAndPort.slice(colon + 1)];
}

export class TokenType extends TextType {
  override readonly key = "Token";
  override show(v: string): string {
    return `Token(${quote(v)})`;
  }
}

export const url = new UrlType();
export const token = new TokenType();
