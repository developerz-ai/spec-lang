// Writes dist/: the extension as one file, and the licenses of what is in it.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

const HERE = import.meta.dir;
const DIST = join(HERE, "dist");
/** What the extension is built from besides its own files. */
const PARTS = ["vscode-languageclient", "@dagrejs/dagre"];

export const bundle = () =>
  Bun.build({ entrypoints: [join(HERE, "src/extension.ts")], target: "node", format: "cjs", external: ["vscode"], minify: true });

type Manifest = { name: string; version: string; license?: string; dependencies?: Record<string, string> };

/** The directory of a package, as `from` finds it. */
function directory(name: string, from: string): string {
  for (let dir = from; dir !== dirname(dir); dir = dirname(dir)) {
    const found = join(dir, "node_modules", name);
    if (existsSync(join(found, "package.json"))) return found;
  }
  throw new Error(`${name} is not installed: \`bun install\` in editors/`);
}

/** Each package of the bundle once, with those that it needs. */
function packages(): Map<string, string> {
  const found = new Map<string, string>();
  const open = PARTS.map((name): [string, string] => [name, HERE]);
  for (let next = open.pop(); next; next = open.pop()) {
    const dir = directory(...next);
    const { name, version, license, dependencies } = createRequire(import.meta.url)(join(dir, "package.json")) as Manifest;
    if (found.has(`${name} ${version}`)) continue;
    const file = readdirSync(dir).find((f) => /^licen[cs]e/i.test(f));
    found.set(`${name} ${version}`, file ? readFileSync(join(dir, file), "utf8").trim() : `License: ${license ?? "not said"}`);
    open.push(...Object.keys(dependencies ?? {}).map((d): [string, string] => [d, dir]));
  }
  return found;
}

export const notices = () =>
  [...packages()]
    .sort()
    .map(([name, text]) => `${name}\n${"=".repeat(name.length)}\n\n${text}\n`)
    .join("\n");

if (import.meta.main) {
  const built = await bundle();
  for (const output of built.outputs) await Bun.write(join(DIST, "extension.js"), output);
  writeFileSync(join(DIST, "NOTICES.txt"), notices());
}
