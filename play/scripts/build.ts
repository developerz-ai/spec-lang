// Puts the page together: `bun scripts/build.ts <wasm>` writes dist/index.html, one file that holds everything it needs.

import { mkdir } from "node:fs/promises";

const root = `${import.meta.dir}/..`;

async function bundle(entry: string, define: Record<string, string> = {}): Promise<string> {
  const built = await Bun.build({ entrypoints: [`${root}/src/${entry}`], minify: true, target: "browser", define });
  const script = await built.outputs[0]?.text();
  if (script === undefined) throw new Error(`${entry} bundled to nothing`);
  return script.trim();
}

/** The style sheet with its fonts inside. */
async function style(): Promise<string> {
  let css = await Bun.file(`${root}/src/page/style.css`).text();
  for (const [url, name] of [...css.matchAll(/url\("\.\.\/\.\.\/fonts\/([\w-]+\.woff2)"\)/g)]) {
    const font = Buffer.from(await Bun.file(`${root}/fonts/${name}`).arrayBuffer()).toString("base64");
    css = css.replace(url, `url("data:font/woff2;base64,${font}")`);
  }
  return css;
}

/** A script inside a page ends at the first `</script`, wherever it stands. */
function inPage(script: string): string {
  return script.replaceAll("</script", "<\\/script");
}

const [wasmPath] = Bun.argv.slice(2);
if (!wasmPath) throw new Error("usage: bun scripts/build.ts <spec_lang_play.wasm>");
const wasm = Buffer.from(await Bun.file(wasmPath).arrayBuffer());
if (wasm.includes("/home/") || wasm.includes("/Users/")) throw new Error("the wasm names a path of the machine that built it");
const packed = Buffer.from(Bun.gzipSync(wasm, { level: 9 }));

const worker = await bundle("engine/worker-entry.ts");
const script = await bundle("page/main.ts", { ENGINE_SCRIPT: JSON.stringify(worker) });
const parts: Record<string, string> = { STYLE: await style(), ENGINE: packed.toString("base64"), SCRIPT: inPage(script) };
const template = await Bun.file(`${root}/src/page/index.html`).text();
const page = template.replace(/\/\*(STYLE|ENGINE|SCRIPT)\*\//g, (_, part: string) => parts[part] ?? "");

await mkdir(`${root}/dist`, { recursive: true });
await Bun.write(`${root}/dist/engine.wasm`, wasm);
await Bun.write(`${root}/dist/index.html`, page);
const kb = (bytes: number) => `${(bytes / 1000).toFixed(0)} kB`;
console.log(`dist/index.html ${kb(page.length)}; the interpreter in it ${kb(wasm.length)}, ${kb(packed.length)} gzipped`);
