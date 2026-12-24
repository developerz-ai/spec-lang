// The interpreter: the WebAssembly module of src/crates/play behind typed calls. The boundary is that crate's `boundary.rs`.

import type { Break, Fix, Opened, Ran, Replay, Source, Tried } from "./protocol.ts";

type Exports = {
  memory: WebAssembly.Memory;
  play_input(bytes: number): number;
  play_output(): number;
  play_open(): number;
  play_run(unit: number, traces: number): number;
  play_replay(unit: number): number;
  play_mends(unit: number): number;
  play_breaks(): number;
  play_try(edit: number): number;
};

export class Interpreter {
  #wasm: Exports;

  private constructor(wasm: Exports) {
    this.#wasm = wasm;
  }

  /** The module imports nothing: no clock, no random source, no way out. */
  static async start(module: WebAssembly.Module): Promise<Interpreter> {
    const instance = await WebAssembly.instantiate(module, {});
    return new Interpreter(instance.exports as unknown as Exports);
  }

  /** Load, check and lint a program; it stays open for the calls below. */
  open(files: Source[]): Opened {
    // NUL separates the parts, so a text cannot hold one.
    const parts = files.flatMap((f) => [f.path, f.text.replaceAll("\0", "\u{FFFD}")]);
    const bytes = new TextEncoder().encode(files.length === 0 ? "" : `${parts.join("\0")}\0`);
    const at = this.#wasm.play_input(bytes.length);
    new Uint8Array(this.#wasm.memory.buffer, at, bytes.length).set(bytes);
    return this.#answer(this.#wasm.play_open());
  }

  /** Every check of one unit. A law tries `traces` traces, or as many as `spec-lang test`. */
  run(unit: number, traces = 0): Ran {
    return this.#answer(this.#wasm.play_run(unit, traces));
  }

  /** Step through a test that takes no arguments; `null` when there is nothing to step through. */
  replay(unit: number): Replay | null {
    return this.#answer(this.#wasm.play_replay(unit));
  }

  /** Small edits with which the red check of a unit passes and no green one fails, each tried. */
  mends(unit: number): Fix[] {
    return this.#answer(this.#wasm.play_mends(unit));
  }

  /** Every small wrong edit, untried. */
  breaks(): Break[] {
    return this.#answer(this.#wasm.play_breaks());
  }

  /** What comes of one of them, by its number. */
  tried(edit: number): Tried {
    return this.#answer(this.#wasm.play_try(edit));
  }

  #answer<T>(length: number): T {
    const bytes = new Uint8Array(this.#wasm.memory.buffer, this.#wasm.play_output(), length);
    return JSON.parse(new TextDecoder().decode(bytes)) as T;
  }
}
