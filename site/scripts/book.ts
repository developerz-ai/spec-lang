// Which Markdown of the repository is a page, and where it stands in the sidebar.

import { join } from "node:path";
import { ROOT, treeFiles } from "../../scripts/lib/files.ts";

/** The groups of the sidebar, in order: globs, and what a file of them must not match. */
const GROUPS: { name: string; files: string[] }[] = [
  { name: "The language", files: ["docs/README.md", "docs/idea/README.md", "docs/idea/*.md"] },
  { name: "Decisions", files: ["docs/decisions/README.md", "docs/decisions/*.md"] },
  { name: "Libraries", files: ["libs/README.md", "libs/**/README.md"] },
  {
    name: "The toolchain",
    files: ["src/README.md", "{play,editors,site}/README.md", "src/{corpus,golden}/README.md", "src/crates/*/README.md"],
  },
  {
    name: "Programs that run",
    files: ["pocs/*/{README,findings}.md", "pocs/*/{docs,parity,assets,libs}/**/*.md", "src/corpus/*/README.md"],
  },
  { name: "Proofs of concept, as planned", files: ["docs/pocs/README.md", "docs/pocs/**/*.md"] },
  { name: "The repository", files: ["*.md", "docs/*.md", "scripts/{corpus,loop,release}/README.md"] },
];

/** For agents that work in the repository; the front page; diagrams that GitHub draws and this site does not. */
const NOT_PAGES = ["**/{CLAUDE,AGENTS}.md", "README.md", "pocs/*/docs/views/**"];

export type Group = { name: string; files: string[] };

export function groups(files = treeFiles()): Group[] {
  const taken = new Set<string>();
  const markdown = files.filter((f) => f.endsWith(".md") && !matches(NOT_PAGES, f));
  return GROUPS.map(({ name, files: globs }) => {
    // The globs are in the order of reading: the README of a folder before what it lists.
    const found = globs.flatMap((glob) => markdown.filter((f) => matches([glob], f)).sort());
    const own = [...new Set(found)].filter((f) => !taken.has(f));
    for (const f of own) taken.add(f);
    return { name, files: own };
  }).filter((g) => g.files.length > 0);
}

const matches = (globs: string[], file: string): boolean => globs.some((g) => new Bun.Glob(g).match(file));

export const read = (file: string): Promise<string> => Bun.file(join(ROOT, file)).text();
