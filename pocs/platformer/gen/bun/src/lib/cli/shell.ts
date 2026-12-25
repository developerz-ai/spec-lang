// The `cli` library's runtime for TypeScript (libs/cli/real/ts): what a user of the shell sees, whatever the app does.
// Exit codes: 0 done, 1 refused, 2 usage, 3 store.

import { writeSync } from "node:fs";
import * as rt from "../../runtime/index.ts";
import type { StoreError } from "./store/store-error.ts";
import { isSystemError } from "./store/system-error.ts";

export const EXIT = { ok: 0, refused: 1, usage: 2, store: 3 } as const;

export type Environment = Readonly<Record<string, string | undefined>>;

export interface Output {
  readonly stdout: string;
  readonly stderr: string;
  readonly code: number;
}

export const DONE: Output = { stdout: "", stderr: "", code: EXIT.ok };

export function failure(message: string, code: number): Output {
  return { stdout: "", stderr: `error: ${message}\n`, code };
}

export function storeFailure(error: StoreError, path: string): Output {
  if (error === "contended") return failure("Contended", EXIT.refused);
  return failure(`store ${path}: ${error}`, EXIT.store);
}

/** What the program itself says that it cannot go on: a claim is broken, an `Int` has no room. */
export function stopped(e: unknown): Output {
  if (e instanceof rt.Stop || e instanceof rt.Blocked) return failure(e.message, EXIT.refused);
  return failure(bugOf(e), EXIT.refused);
}

/** A bug of a runtime, by its name alone, for a message can have a value in it: an address, a header, a body. */
export function bugOf(e: unknown): string {
  return `E-RUNTIME: ${e instanceof Error ? e.name : typeof e}`;
}

/** `@bin("todo")`, else the app's name. */
export function binOf<W>(app: rt.App<W>): string {
  const v = app.notes.find((n) => n.library === "cli" && n.name === "bin")?.args[0]?.value;
  return v?.kind === "text" ? v.value : app.name;
}

/** `@store(file(path))`, or where `<BIN>_STORE` says; none for an app that keeps nothing. */
export function storePath<W>(app: rt.App<W>, env: Environment): string | undefined {
  const v = app.notes.find((n) => n.library === "cli" && n.name === "store")?.args[0]?.value;
  const path = v?.kind === "variant" && v.name === "file" ? v.args[0]?.value : undefined;
  return path?.kind === "text" ? (variable(app, env, "STORE") ?? path.value) : undefined;
}

/** What `<BIN>_<NAME>` says, when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`. */
export function variable<W>(app: rt.App<W>, env: Environment, name: string): string | undefined {
  return env[`${binOf(app).toUpperCase().replaceAll("-", "_")}_${name}`] || undefined;
}

export function writeAll(fd: number, text: string): void {
  if (text === "") return;
  const bytes = Buffer.from(text, "utf8");
  for (let done = 0; done < bytes.length; ) done += writeSync(fd, bytes, done);
}

/** For whoever runs an app that stays, on standard error. What nobody takes is dropped: what was done is done. */
export function toLog(text: string): void {
  try {
    writeAll(2, text);
  } catch (e) {
    if (!isSystemError(e)) throw e;
  }
}
