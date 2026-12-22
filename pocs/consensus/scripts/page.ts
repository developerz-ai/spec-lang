// Writes the page that replays every history of mistakes/, one file that needs nothing else: bun scripts/page.ts [file]
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { history, lawText, load, mistakes, POC, plant } from "./lib/mistakes.ts";
import { frames } from "./lib/replay.ts";
import type { History } from "./page/page.ts";

const at = join(import.meta.dir, "page");
const histories = await Promise.all(
  mistakes.map(async (m): Promise<History> => {
    const all = frames(await load(plant(m)), history(m.name));
    const laws = (all.at(-1)?.broken ?? []).map((name) => ({ name, text: lawText(name) }));
    return { name: m.name, about: m.about, known: m.known, laws, frames: all };
  }),
);
const built = await Bun.build({ entrypoints: [join(at, "page.ts")], target: "browser", minify: true });
const [script] = built.outputs;
if (!script) throw new Error("page.ts built to nothing");

const parts: Record<string, string> = {
  "/* style.css */": readFileSync(join(at, "style.css"), "utf8"),
  "/* page.ts */": await script.text(),
  "[]</script>": `${JSON.stringify(histories).replaceAll("<", "\\u003c")}</script>`,
};
let page = readFileSync(join(at, "index.html"), "utf8");
for (const [mark, text] of Object.entries(parts)) {
  if (!page.includes(mark)) throw new Error(`index.html has no ${mark}`);
  page = page.replace(mark, () => text);
}
const file = resolve(process.argv[2] ?? join(POC, "dist/consensus.html"));
mkdirSync(dirname(file), { recursive: true });
writeFileSync(file, page);
console.log(file);
