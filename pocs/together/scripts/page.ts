// Puts the page together: `bun scripts/page.ts` writes web/dist/index.html, one file that holds everything it needs.
import { mkdirSync } from "node:fs";
import { join } from "node:path";

const web = join(import.meta.dir, "../web");

export async function build(): Promise<string> {
  const built = await Bun.build({ entrypoints: [join(web, "main.ts")], minify: true, target: "browser" });
  const script = await built.outputs[0]?.text();
  if (!script) throw new Error("web/main.ts bundled to nothing");
  const parts: Record<string, string> = {
    STYLE: await Bun.file(join(web, "style.css")).text(),
    // A script inside a page ends at the first `</script`, wherever it stands.
    SCRIPT: script.replaceAll("</script", "<\\/script"),
  };
  const template = await Bun.file(join(web, "index.html")).text();
  return template.replace(/\/\*(STYLE|SCRIPT)\*\//g, (_, part: string) => parts[part] ?? "");
}

if (import.meta.main) {
  mkdirSync(join(web, "dist"), { recursive: true });
  const page = await build();
  await Bun.write(join(web, "dist/index.html"), page);
  console.log(`web/dist/index.html, ${(page.length / 1000).toFixed(0)} kB`);
}
