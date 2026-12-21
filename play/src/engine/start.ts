// Starts the workers from what the page carries: the interpreter, compressed, and the script of a worker. Both are in
// the page, so it needs no server and no network, and works from a folder.

import { Pool, type Thread } from "./pool.ts";

export async function startPool(wasm: string, script: string): Promise<Pool> {
  const module = await WebAssembly.compile(await inflate(wasm));
  const url = URL.createObjectURL(new Blob([script], { type: "text/javascript" }));
  const spawn = (): Thread => {
    const worker = new Worker(url);
    worker.postMessage({ boot: module });
    return worker as unknown as Thread;
  };
  // One core stays for the page. More than four add little: programs here have a handful of laws.
  const cores = navigator.hardwareConcurrency || 2;
  return new Pool(spawn, Math.min(4, Math.max(1, cores - 1)));
}

/** The bytes of a gzip file written in base64. */
async function inflate(base64: string): Promise<ArrayBuffer> {
  const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
  return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}
