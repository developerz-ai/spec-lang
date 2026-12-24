// The parts of a page that holds the interpreter: scripts, styles, fonts, the interpreter itself. `build.ts` puts them
// into one file; the site (site/scripts/) puts the same ones beside its pages.

export const ROOT = `${import.meta.dir}/..`;

export async function bundle(entry: string, define: Record<string, string> = {}): Promise<string> {
  const built = await Bun.build({ entrypoints: [entry], minify: true, target: "browser", define });
  const script = await built.outputs[0]?.text();
  if (script === undefined) throw new Error(`${entry} bundled to nothing`);
  return script.trim();
}

/** The script of a worker. */
export const worker = (): Promise<string> => bundle(`${ROOT}/src/engine/worker-entry.ts`);

/** Style sheets one after the other; `url` says where a font of theirs is. */
export async function style(sheets: string[], url: (font: string) => string | Promise<string>): Promise<string> {
  let css = (await Promise.all(sheets.map((s) => Bun.file(s).text()))).join("\n");
  for (const [from, name = ""] of [...css.matchAll(/url\("\.\.\/\.\.\/fonts\/([\w-]+\.woff2)"\)/g)]) {
    css = css.replace(from, `url("${await url(name)}")`);
  }
  return css;
}

export const sheet = (name: "base" | "board" | "page"): string => `${ROOT}/src/page/${name}.css`;

export const font = (name: string): Bun.BunFile => Bun.file(`${ROOT}/fonts/${name}`);

/** The interpreter as built and as it travels. */
export async function interpreter(path: string): Promise<{ wasm: Uint8Array<ArrayBuffer>; packed: Uint8Array<ArrayBuffer> }> {
  const wasm = await Bun.file(path).bytes();
  const text = Buffer.from(wasm.buffer);
  if (text.includes("/home/") || text.includes("/Users/")) throw new Error("the wasm names a path of the machine that built it");
  return { wasm, packed: Bun.gzipSync(wasm, { level: 9 }) };
}
