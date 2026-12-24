// Puts the page together: `bun scripts/build.ts <wasm>` writes dist/index.html, one file that holds everything it needs,
// the notices of others too, for it is passed on alone. They lie beside it as LICENSES.txt as well.

import { mkdir } from "node:fs/promises";
import { licenses } from "./licenses.ts";
import { bundle, font, interpreter, ROOT, sheet, style, worker } from "./parts.ts";

/** A script inside a page ends at the first `</script`, wherever it stands. */
function inPage(script: string): string {
  return script.replaceAll("</script", "<\\/script");
}

const [wasmPath] = Bun.argv.slice(2);
if (!wasmPath) throw new Error("usage: bun scripts/build.ts <spec_lang_play.wasm>");
const { wasm, packed } = await interpreter(wasmPath);
const inline = async (name: string) => `data:font/woff2;base64,${Buffer.from(await font(name).arrayBuffer()).toString("base64")}`;
const script = await bundle(`${ROOT}/src/page/main.ts`, { WORKER: JSON.stringify(await worker()) });
const notices = await licenses();
const parts: Record<string, string> = {
  STYLE: await style([sheet("base"), sheet("board"), sheet("page")], inline),
  ENGINE: Buffer.from(packed).toString("base64"),
  NOTICES: Buffer.from(Bun.gzipSync(notices, { level: 9 })).toString("base64"),
  SCRIPT: inPage(script),
};
const template = await Bun.file(`${ROOT}/src/page/index.html`).text();
const page = template.replace(/\/\*(STYLE|ENGINE|NOTICES|SCRIPT)\*\//g, (_, part: string) => parts[part] ?? "");

await mkdir(`${ROOT}/dist`, { recursive: true });
await Bun.write(`${ROOT}/dist/engine.wasm`, wasm);
await Bun.write(`${ROOT}/dist/LICENSES.txt`, notices);
await Bun.write(`${ROOT}/dist/index.html`, page);
const kb = (bytes: number) => `${(bytes / 1000).toFixed(0)} kB`;
console.log(`dist/index.html ${kb(page.length)}; the interpreter in it ${kb(wasm.length)}, ${kb(packed.length)} gzipped`);
