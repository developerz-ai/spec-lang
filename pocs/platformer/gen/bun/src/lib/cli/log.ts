// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the calls of an app, written down for
// `spec-lang retrace`. libs/cli/README.md says what a line holds, for every language.

import { fstatSync, openSync } from "node:fs";
import type * as rt from "../../runtime/index.ts";
import { type Environment, variable, writeAll } from "./shell.ts";
import { encode, Full, quote } from "./store/codec.ts";
import { isSystemError } from "./store/system-error.ts";

/** A call that ended: `args` in the order of the parameters, one that was left out is `undefined`. */
export interface Ended<W> {
  readonly rule: rt.RuleInfo<W>;
  readonly args: readonly unknown[];
  readonly reply: rt.Reply;
  /** The store it read, and the one that took its place. */
  readonly read: Uint8Array | undefined;
  readonly wrote: Uint8Array | undefined;
}

/** Where `<BIN>_LOG` says that the calls go. */
export class CallLog {
  private constructor(
    readonly path: string,
    private readonly fd: number,
  ) {}

  /** `undefined` where nobody asks for one. */
  static of<W>(app: rt.App<W>, env: Environment): CallLog | Unwritable | undefined {
    const path = variable(app, env, "LOG");
    if (path === undefined) return undefined;
    try {
      return new CallLog(path, openSync(path, "a", 0o600));
    } catch (e) {
      if (!isSystemError(e)) throw e;
      return new Unwritable(path);
    }
  }

  /** Whoever calls it holds the store's lock. Gives what went wrong. */
  add<W>(app: rt.App<W>, call: Ended<W>): Unwritable | undefined {
    try {
      writeAll(this.fd, linesOf(app, call, fstatSync(this.fd).size === 0));
      return undefined;
    } catch (e) {
      if (!isSystemError(e)) throw e;
      return new Unwritable(this.path);
    }
  }
}

export class Unwritable {
  readonly message: string;
  constructor(path: string) {
    this.message = `log ${path}: unwritable`;
  }
}

/** What an app says that writes none, when one is asked for. */
export function unlogged<W>(app: rt.App<W>, env: Environment): string {
  if (variable(app, env, "LOG") === undefined) return "";
  return "no log: an app writes one that has a store and in which nothing waits\n";
}

/** The lines of a call; `first`: the log is empty. */
export function linesOf<W>(app: rt.App<W>, { rule, args, reply, read, wrote }: Ended<W>, first: boolean): string {
  const labelled = app.hidden?.calls[rule.id] ?? [];
  const hidden: string[] = [];
  const shown = (name: string, type: rt.Type, value: unknown): string | undefined => {
    if (!labelled.includes(name)) {
      try {
        return encode(type, value);
      } catch (e) {
        if (!(e instanceof Full)) throw e;
      }
    }
    hidden.push(name);
    return undefined;
  };
  const given = rule.params.flatMap((p, i) => {
    if (args[i] === undefined && !labelled.includes(p.name)) return [];
    const value = shown(p.name, p.type, args[i]);
    return value === undefined ? [] : [`${quote(p.name)}:${value}`];
  });
  const unknown = hidden.length > 0;
  const gave = reply.kind === "Err" ? quote(reply.error.name) : shown("reply", rule.result, reply.value);
  const members = [
    `"rule":${quote(rule.id)}`,
    `"args":{${given.join(",")}}`,
    ...(gave === undefined ? [] : [`"${reply.kind === "Err" ? "fails" : "ok"}":${gave}`]),
    `"from":"${hash(read)}"`,
    ...(hidden.length === 0 ? [] : [`"hidden":[${hidden.map(quote).join(",")}]`]),
  ];
  const world = (bytes: Uint8Array | undefined) => (bytes === undefined ? "" : worldLine(app, bytes));
  // Whoever makes the calls again cannot make this one, and goes on from what it left.
  return `${first ? world(read) : ""}{${members.join(",")}}\n${unknown ? world(wrote) : ""}`;
}

/** A store as a line. No text of JSON has a line feed in it as it is, so all of them are white space. */
function worldLine<W>(app: rt.App<W>, store: Uint8Array): string {
  const text =
    app.hidden?.world === true
      ? "null"
      : Buffer.from(store)
          .toString("utf8")
          .replace(/[\r\n]/g, "");
  return `{"world":${text}}\n`;
}

/** FNV-1a, 64 bits. */
function hash(bytes: Uint8Array = new Uint8Array()): string {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16).padStart(16, "0");
}
