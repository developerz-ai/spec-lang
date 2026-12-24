// The spec-lang runtime of the TypeScript printer: values that stand for something else: `Id[T]`, `Url`, `Token`.

import type { Int } from "./int.ts";
import { compareText, quote } from "./text.ts";
import { once, TextType, Type, WholeType, type Worded } from "./types.ts";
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
export class UrlType extends Type<string> implements Worded<string> {
  readonly key = "Url";
  compare(a: string, b: string): number {
    return Math.sign(compareText(a, b));
  }
  show(v: string): string {
    return `url${quote(v)}`;
  }
  text(v: string): string {
    return v;
  }
  read(word: string): string | undefined {
    return isWritten(word) ? word : undefined;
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

/** The schemes whose hosts are names of the network, and the port each has when none is written. */
const SPECIAL: ReadonlyMap<string, string> = new Map([
  ["http", "80"],
  ["ws", "80"],
  ["https", "443"],
  ["wss", "443"],
  ["ftp", "21"],
  ["file", ""],
]);

/** Whether an address is written as a literal has it: with a host, in the normal form, without a `\` and a brace. */
function isWritten(text: string): boolean {
  const [before, fragment] = parted(text, "#");
  const [address, query] = parted(before, "?");
  const at = address.indexOf("://");
  if (at < 0) return false;
  const [scheme, rest] = [address.slice(0, at), address.slice(at + 3)];
  const usual = SPECIAL.get(scheme);
  const [both] = parted(rest, "/");
  const path = rest.slice(both.length);
  const sign = both.lastIndexOf("@");
  const who = sign < 0 ? undefined : both.slice(0, sign);
  const place = both.slice(sign + 1);
  const end = place.startsWith("[") ? place.indexOf("]") + 1 : place.indexOf(":");
  const host = end <= 0 ? (end < 0 || place.startsWith("[") ? place : "") : place.slice(0, end);
  const port = place.slice(host.length);
  return (
    /^[!-~]*$/.test(text) &&
    !/["<>\\{}]/.test(text) &&
    /^[a-z][a-z0-9+.-]*$/.test(scheme) &&
    (who === undefined || /^(?:[^:;=@[\]^`|]+|[^:;=@[\]^`|]*:[^:;=@[\]^`|]+)$/.test(who)) &&
    isHost(host, usual !== undefined) &&
    (port === "" ||
      (/^:(?:0|[1-9][0-9]{0,4})$/.test(port) && Number(port.slice(1)) <= 65_535 && port !== `:${usual}`)) &&
    // Of a file there is neither a user nor a port, and one here has no host.
    (scheme !== "file" || (who === undefined && port === "" && host !== "localhost")) &&
    !(path === "" && usual !== undefined) &&
    // `.` and `..` are never written: they lead elsewhere. Nor is the `C|` of a file, which is `C:`.
    !/[\^`]|\/(?:\.|%2e){1,2}(?:\/|$)/i.test(path) &&
    !(scheme === "file" && /^\/[a-z]\|(?:\/|$)/i.test(path)) &&
    !(usual !== undefined && query?.includes("'")) &&
    !fragment?.includes("`")
  );
}

function isHost(host: string, isSpecial: boolean): boolean {
  if (host.startsWith("[")) return host.endsWith("]") && isSix(host.slice(1, -1));
  if (host === "" || /[:@[\]^|]/.test(host)) return false;
  // Which names outside of ASCII there are is in tables that are not here.
  if (!isSpecial) return true;
  if (/[%A-Z]|(?:^|\.)xn--/.test(host)) return false;
  // One that ends in a number is an address of IP version 4.
  if (!/(?:^|\.)(?:[0-9]+|0x[0-9a-f]*)\.?$/.test(host)) return true;
  const parts = host.split(".");
  return parts.length === 4 && parts.every((n) => /^(?:0|[1-9][0-9]{0,2})$/.test(n) && Number(n) <= 255);
}

/** Eight numbers in hexadecimal, the first of the longest runs of zeros as `::`. */
function isSix(text: string): boolean {
  const read = (side: string) => (side === "" ? [] : side.split(":"));
  const [before, after] = text.includes("::") ? text.split("::", 2) : [text, undefined];
  const [first, last] = [read(before ?? ""), read(after ?? "")];
  const missing = after === undefined ? 0 : Math.max(0, 8 - first.length - last.length);
  const all = [...first, ...Array.from({ length: missing }, () => "0"), ...last];
  if (all.length !== 8 || !all.every((n) => /^(?:0|[1-9a-f][0-9a-f]{0,3})$/.test(n))) return false;
  const run = (at: number): number => (all[at] === "0" ? 1 + run(at + 1) : 0);
  const longest = Math.max(...all.map((_, at) => run(at)));
  if (longest < 2) return text === all.join(":");
  const at = all.findIndex((_, i) => run(i) === longest);
  return text === `${all.slice(0, at).join(":")}::${all.slice(at + longest).join(":")}`;
}

export class TokenType extends TextType {
  override readonly key = "Token";
  override show(v: string): string {
    return `Token(${quote(v)})`;
  }
}

export const url = new UrlType();
export const token = new TokenType();
