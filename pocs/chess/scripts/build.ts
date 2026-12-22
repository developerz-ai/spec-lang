// Builds the page: the printed program and what draws it, as files a browser opens. bun build.ts [<dir>]

import { cp } from "node:fs/promises";
import { join } from "node:path";

export const files = ["index.html", "page.css", "page.js", "thinker.js"] as const;

export async function build(outdir: string): Promise<void> {
  const here = import.meta.dir;
  const built = await Bun.build({
    entrypoints: [join(here, "page.ts"), join(here, "thinker.ts")],
    outdir,
    target: "browser",
    minify: true,
  });
  if (!built.success) throw new AggregateError(built.logs, "the page does not build");
  for (const file of ["index.html", "page.css"]) await cp(join(here, file), join(outdir, file));
}

if (import.meta.main) {
  const outdir = Bun.argv[2] ?? join(import.meta.dir, "../dist/page");
  await build(outdir);
  console.log(outdir);
}
