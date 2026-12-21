// A program in the fragment of a link: the files as JSON, deflated, in URL-safe base64. A fragment stays in the browser.

import type { Source } from "../engine/protocol.ts";

/** What the fragment starts with. A change of the format changes it. */
const FORMAT = "#p1=";

/** The most text a link may unpack to, in bytes: a short link can hold a very long text. */
export const LIMIT = 1_000_000;

export async function toFragment(files: Source[]): Promise<string> {
  const json = JSON.stringify(files.map((f) => [f.path, f.text]));
  const packed = await new Response(new Blob([json]).stream().pipeThrough(new CompressionStream("deflate-raw"))).arrayBuffer();
  const base64 = btoa(Array.from(new Uint8Array(packed), (b) => String.fromCharCode(b)).join(""));
  return FORMAT + base64.replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

/** The program of a link; `null` when the fragment is not one. Throws when it is one that cannot be read. */
export async function fromFragment(fragment: string): Promise<Source[] | null> {
  if (!fragment.startsWith(FORMAT)) return null;
  const base64 = fragment.slice(FORMAT.length).replaceAll("-", "+").replaceAll("_", "/");
  const packed = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
  const files: unknown = JSON.parse(await unpack(packed));
  if (!Array.isArray(files) || files.length === 0 || !files.every(isFile)) throw new Error("the link holds no program");
  return files.map(([path, text]) => ({ path, text }));
}

function isFile(file: unknown): file is [string, string] {
  if (!Array.isArray(file) || file.length !== 2) return false;
  const [path, text] = file;
  return typeof text === "string" && typeof path === "string" && /^[\w-]+(\/[\w-]+)*\.slg$/.test(path);
}

async function unpack(packed: Uint8Array<ArrayBuffer>): Promise<string> {
  const reader = new Blob([packed]).stream().pipeThrough(new DecompressionStream("deflate-raw")).getReader();
  const decoder = new TextDecoder();
  let text = "";
  let size = 0;
  for (let chunk = await reader.read(); !chunk.done; chunk = await reader.read()) {
    size += chunk.value.length;
    if (size > LIMIT) throw new Error(`the link holds more than ${LIMIT} bytes`);
    text += decoder.decode(chunk.value, { stream: true });
  }
  return text + decoder.decode();
}
