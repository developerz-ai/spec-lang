// The files beside the pages: scripts, style sheets, fonts, the interpreter. The name of each holds a hash of what is in
// it, so a page never meets a file of another build.

import { basename, join } from "node:path";
import { bundle, font, interpreter, sheet, style, worker } from "../../play/scripts/parts.ts";

const SRC = join(import.meta.dir, "../src");

export type Assets = {
  /** Of every page. */
  site: { css: string; js: string };
  /** Of a page with a board. */
  live: { css: string; js: string };
  front: { css: string; js: string };
  play: { css: string; js: string };
  engine: string;
  search: string;
  /** Fonts that the first screen needs. */
  early: string[];
};

export type Files = Map<string, string | Uint8Array>;

const FONTS = { early: ["sans.woff2", "hand.woff2", "mono.woff2"], late: ["mono-bold.woff2"] };

/** Every asset, put into `files`; `search` is the index the search reads. */
export async function assets(wasm: string, search: string, files: Files): Promise<Assets> {
  const add = (name: string, content: string | Uint8Array): string => {
    const hash = new Bun.CryptoHasher("sha256").update(content).digest("hex").slice(0, 10);
    const address = `assets/${name.replace(".", `.${hash}.`)}`;
    files.set(address, content);
    return address;
  };
  const fonts = new Map<string, string>();
  for (const name of [...FONTS.early, ...FONTS.late]) fonts.set(name, add(name, await font(name).bytes()));
  // A style sheet and a script are in the same folder as what they name.
  const css = async (name: string, sheets: string[]) => add(`${name}.css`, await style(sheets, (f) => basename(fonts.get(f) ?? "")));
  const own = (name: string) => join(SRC, `${name}.css`);

  const { packed } = await interpreter(wasm);
  const engine = add("engine.wasm.gz", packed);
  const define = {
    ENGINE: JSON.stringify(basename(engine)),
    WORKER: JSON.stringify(basename(add("worker.js", await worker()))),
  };
  const js = async (name: string) => add(`${name}.js`, await bundle(join(SRC, `${name}.ts`), define));
  return {
    site: { css: await css("site", [sheet("base"), own("site")]), js: await js("site") },
    live: { css: await css("live", [sheet("board"), own("live")]), js: await js("live") },
    front: { css: await css("front", [sheet("board"), own("live"), own("front")]), js: await js("front") },
    play: { css: await css("play", [sheet("base"), sheet("board"), sheet("page"), own("play")]), js: await js("play") },
    engine,
    search: add("search.json", search),
    early: FONTS.early.map((name) => fonts.get(name) ?? ""),
  };
}
