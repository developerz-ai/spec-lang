// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.
// One rule call against the store: the lock from before the read until after the write, the world read
// strictly (its types, then the program's laws about a world alone), an atomic replace when it changed.

import { readFileSync } from "node:fs";
import * as rt from "../../../runtime/index.ts";
import { replaceAtomically } from "./atomic-write.ts";
import { type Form, Full, OtherApp, Unfit } from "./codec.ts";
import { readJson } from "./json-reader.ts";
import { LOCK_WAIT_MS, type LockMode, lock } from "./lock.ts";
import type { StoreError } from "./store-error.ts";
import { isSystemError } from "./system-error.ts";

export type Session<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: StoreError };

/** Strict UTF-8; a byte-order mark is kept, so the JSON reader refuses it. */
const utf8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

/** A missing store is the initial world; anything else that is not a world of the program is unreadable. */
export function load<W extends rt.Machine, V>(
  program: rt.Program<W, V>,
  form: Form<W>,
  w: W,
  path: string,
): Session<Uint8Array | undefined> {
  const unreadable = { ok: false, error: "unreadable" } as const;
  let bytes: Uint8Array;
  try {
    bytes = readFileSync(path);
  } catch (e) {
    if (!isSystemError(e)) throw e;
    return e.code === "ENOENT" ? { ok: true, value: undefined } : unreadable;
  }
  let text: string;
  try {
    text = utf8.decode(bytes);
  } catch (e) {
    if (!(e instanceof TypeError)) throw e;
    return unreadable;
  }
  const json = readJson(text);
  if (!json.ok) return unreadable;
  try {
    form.decode(json.value, w);
    if (!rt.lawful(program, w, rt.still)) return unreadable;
  } catch (e) {
    if (e instanceof OtherApp) return { ok: false, error: e.error };
    if (e instanceof Unfit || e instanceof rt.Failure || e instanceof rt.Stop) return unreadable;
    throw e;
  }
  return { ok: true, value: bytes };
}

/**
 * Replaces the store by the world as it is now, and gives its bytes: `old`, which was read, when it holds that already.
 */
export function save<W>(form: Form<W>, w: W, path: string, old: Uint8Array | undefined): Session<Uint8Array> {
  let text: string;
  try {
    text = form.encode(w);
  } catch (e) {
    if (e instanceof Full) return { ok: false, error: "full" };
    throw e;
  }
  const bytes = Buffer.from(text, "utf8");
  // Byte-identical: the commit is already on disk, so the replace is skipped.
  if (old !== undefined && bytes.equals(old)) return { ok: true, value: old };
  return replaceAtomically(path, bytes, process.pid) ? { ok: true, value: bytes } : { ok: false, error: "unwritable" };
}

/**
 * Runs `body` on the stored world with the lock held from before the read until after the write. `commit` false
 * (a refusal, or a rule that only reads) leaves the store as it is. A shared lock is never followed by a write.
 * `last` is told what was read and what was written, before the lock is let go.
 */
export function withStore<W extends rt.Machine, V, T>(
  program: rt.Program<W, V>,
  form: Form<W>,
  w: W,
  path: string,
  mode: LockMode,
  body: () => { readonly commit: boolean; readonly value: T },
  last: (value: T, read: Uint8Array | undefined, wrote: Uint8Array | undefined) => void,
): Session<T> {
  const held = lock(path, mode, LOCK_WAIT_MS);
  if (!held.ok) return held;
  try {
    const loaded = load(program, form, w, path);
    if (!loaded.ok) return loaded;
    const step = body();
    let wrote: Uint8Array | undefined;
    if (step.commit) {
      if (mode === "shared") throw new Error("a rule under a shared lock tried to write the store");
      const saved = save(form, w, path, loaded.value);
      if (!saved.ok) return saved;
      if (saved.value !== loaded.value) wrote = saved.value;
    }
    last(step.value, loaded.value, wrote);
    return { ok: true, value: step.value };
  } finally {
    held.release();
  }
}
