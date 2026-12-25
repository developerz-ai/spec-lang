// The tree-sitter command line on this repository's grammar: parse many texts at once, and ask what a query captures.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EDITORS, type Source } from "./files.ts";

export const GRAMMAR = join(EDITORS, "tree-sitter-slg");

/** `start` and `end` count UTF-16 units, as an editor does. */
export type Capture = { name: string; line: number; start: number; end: number; text: string };

const LIBRARIES = join(EDITORS, "node_modules/.cache/tree-sitter");

export function treeSitter(args: string[]): { ok: boolean; stdout: string; stderr: string } {
  mkdirSync(LIBRARIES, { recursive: true });
  // By Bun, and the grammar by its own runtime: else both ask for a Node that not every machine has.
  const run = Bun.spawnSync([process.execPath, join(EDITORS, "node_modules/.bin/tree-sitter"), ...args], {
    cwd: GRAMMAR,
    env: { ...process.env, TREE_SITTER_LIBDIR: LIBRARIES, TREE_SITTER_JS_RUNTIME: "native" },
  });
  return { ok: run.exitCode === 0, stdout: run.stdout.toString(), stderr: run.stderr.toString() };
}

/** Runs `use` with a directory that is gone afterwards. */
export function inScratch<T>(use: (dir: string) => T): T {
  const dir = mkdtempSync(join(tmpdir(), "slg-editors-"));
  try {
    return use(dir);
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/** Writes each text to a file of its own, and a file that lists them, which is how the command takes many. */
function onDisk<T>(sources: Source[], use: (list: string, sourceOf: (path: string) => Source) => T): T {
  return inScratch((dir) => {
    const paths = sources.map((s, i) => {
      const path = join(dir, `${i}.slg`);
      writeFileSync(path, s.text);
      return path;
    });
    const list = join(dir, "list");
    writeFileSync(list, paths.join("\n"));
    const byPath = new Map(paths.map((p, i) => [p, sources[i] as Source]));
    return use(list, (path) => {
      const source = byPath.get(path);
      if (!source) throw new Error(`tree-sitter reports a file it was not given: ${path}`);
      return source;
    });
  });
}

type Summary = { parse_summaries: { file: string; successful: boolean }[] };

/** The names of the texts whose tree holds an ERROR or a MISSING node. */
export function refused(sources: Source[]): string[] {
  return onDisk(sources, (list, sourceOf) => {
    const { stdout, stderr } = treeSitter(["parse", "--quiet", "--json-summary", "--paths", list]);
    const start = stdout.search(/^\{$/m);
    if (start < 0) throw new Error(`tree-sitter parse gave no summary: ${stderr}`);
    const { parse_summaries: all } = JSON.parse(stdout.slice(start)) as Summary;
    if (all.length !== sources.length) throw new Error(`${sources.length} texts given, ${all.length} parsed`);
    return all.filter((s) => !s.successful).map((s) => sourceOf(s.file).name);
  });
}

const CAPTURE = /^\s+pattern:\s*\d+, capture: \d+ - (\S+), start: \((\d+), (\d+)\), end: \((\d+), (\d+)\)/;

/** What `query`, a file, captures in each text, by the text's name. Captures that start with `_` only serve a predicate. */
export function captures(sources: Source[], query: string): Map<string, Capture[]> {
  return onDisk(sources, (list, sourceOf) => {
    const { ok, stdout, stderr } = treeSitter(["query", query, "--captures", "--paths", list]);
    if (!ok) throw new Error(`tree-sitter query: ${stderr}`);
    const found = new Map<string, Capture[]>(sources.map((s) => [s.name, []]));
    let into: Capture[] = [];
    let lines: string[] = [];
    for (const row of stdout.split("\n")) {
      const m = CAPTURE.exec(row);
      if (!m) {
        if (!/^\S+\.slg$/.test(row)) continue;
        const source = sourceOf(row);
        into = found.get(source.name) as Capture[];
        lines = source.text.split("\n");
        continue;
      }
      const [name, line, to] = [m[1] as string, Number(m[2]), Number(m[4])];
      if (name.startsWith("_") || line !== to) continue;
      // The command counts bytes.
      const bytes = Buffer.from(lines[line] ?? "");
      const [start, end] = [m[3], m[5]].map((column) => bytes.subarray(0, Number(column)).toString().length) as [number, number];
      into.push({ name, line, start, end, text: (lines[line] ?? "").slice(start, end) });
    }
    return found;
  });
}
