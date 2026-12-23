// The interpreter as bin/build left it, for the tests that need the real one.

import { Interpreter } from "../src/engine/interpreter.ts";

export async function wasm(): Promise<WebAssembly.Module> {
  const file = Bun.file(`${import.meta.dir}/../dist/engine.wasm`);
  if (!(await file.exists())) throw new Error("play/dist/engine.wasm is missing: run play/bin/build");
  return WebAssembly.compile(await file.arrayBuffer());
}

export async function interpreter(): Promise<Interpreter> {
  return Interpreter.start(await wasm());
}
