// Starts the workers. What they need, the interpreter compressed and the script of a worker, is in the page itself, so
// that it works from a folder without a server, or beside it on the same server, so that many pages share it.

import { Checker } from "./checker.ts";
import { Pool, type Thread } from "./pool.ts";

/** The interpreter as gzip, and the address of a worker's script. */
export type Parts = { packed: BodyInit; worker: string };

export async function startChecker({ packed, worker }: Parts): Promise<Checker> {
  const module = await WebAssembly.compile(await inflate(packed));
  const spawn = (): Thread => {
    const thread = new Worker(worker);
    thread.postMessage({ boot: module });
    return thread as unknown as Thread;
  };
  // One core stays for the page. More than four add little: programs here have a handful of laws.
  const cores = navigator.hardwareConcurrency || 2;
  return new Checker(new Pool(spawn, Math.min(4, Math.max(1, cores - 1))));
}

/** The parts as a page carries them: base64, and the text of the script. */
export function carried(base64: string, script: string): Parts {
  return { packed: decoded(base64), worker: URL.createObjectURL(new Blob([script], { type: "text/javascript" })) };
}

export const decoded = (base64: string): Uint8Array<ArrayBuffer> => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

/** The parts from their addresses. */
export async function fetched(engine: string, worker: string): Promise<Parts> {
  const response = await fetch(engine);
  if (!response.ok || !response.body) throw new Error(`${engine} answered ${response.status}`);
  return { packed: response.body, worker };
}

export function inflate(packed: BodyInit): Promise<ArrayBuffer> {
  const stream = new Response(packed).body;
  if (!stream) throw new Error("there is nothing to unpack");
  return new Response(stream.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
}

/** What a browser lacks when none of this works. */
export const NEEDS = "This page needs WebAssembly, Web Workers and DecompressionStream.";
