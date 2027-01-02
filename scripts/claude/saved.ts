// After an agent has written a file: puts it in its layout and says at once what does not parse, in well under a second,
// instead of a gate saying it minutes later. It builds nothing: a `.slg` file is read by the newest binary that is there.
// Usage, as a hook of .claude/settings.json: bun scripts/claude/saved.ts < event
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";
import { ROOT } from "../lib/files.ts";

const LIMIT = 10_000;

/** What the tool says when it fails; nothing when it is content, or is not installed: the gate asks for tools. */
function complaint(command: string[], cwd: string): string | undefined {
  if (!Bun.which(command[0] as string)) return;
  const { exitCode, stdout, stderr } = Bun.spawnSync(command, { cwd, stdin: "ignore", timeout: LIMIT });
  return exitCode === 0 || exitCode === null ? undefined : `${stdout}${stderr}`.trim();
}

/** The binary of the newest state of src/ that was built, in the folder or in the repository that it is a worktree of. */
function specLang(root: string): string | undefined {
  if (process.env.SPEC_LANG) return process.env.SPEC_LANG;
  const stores = [root, ROOT].map((folder) => join(folder, "tmp/toolchain")).filter((store) => existsSync(store));
  const built = stores.flatMap((store) => readdirSync(store).map((key) => join(store, key, "spec-lang")));
  const at = (path: string): number => statSync(path).mtimeMs;
  return built.filter((path) => existsSync(path)).sort((a, b) => at(b) - at(a))[0];
}

/**
 * What the leg `slg-fmt` asks: not src/golden, whose marks belong to a line, nor editors/fixtures, odd on purpose. The pages of
 * docs/idea lay out their own examples.
 */
export const LAID_OUT = /^(libs|docs\/learn|src\/(corpus|libs)|play\/examples|pocs\/[^/]+\/(src|libs))\/.+\.(slg|md)$/;

function slg(root: string, path: string): string | undefined {
  const binary = specLang(root);
  if (!binary) return;
  // A file of golden/ is wrong on purpose, and a layout would move the marks that say where.
  if (path.startsWith("src/golden/")) return;
  const wrong = complaint([binary, "parse", path], root);
  if (wrong || path.endsWith(".slg")) return wrong ?? complaint([binary, "fmt", path], root);
  // A binary of before 2026-12-25 writes no page, and says so: that is not wrong with the page.
  if (LAID_OUT.test(path)) complaint([binary, "fmt", path], root);
}

/** By itself and not by its path: with one, rustfmt goes on into every module that the file names. */
function rust(root: string, path: string): string | undefined {
  if (!Bun.which("rustfmt")) return;
  const file = join(root, path);
  const before = readFileSync(file);
  const { exitCode, stdout, stderr } = Bun.spawnSync(["rustfmt", "--config-path", join(root, "src")], { stdin: before, timeout: LIMIT });
  if (exitCode !== 0) return exitCode === null ? undefined : stderr.toString().trim();
  if (stdout.length > 0 && !stdout.equals(before)) writeFileSync(file, stdout);
}

/** With the lint of the folder of tooling that the file lies in, when that is installed. */
function script(root: string, path: string): string | undefined {
  const folder = ["scripts", "editors", "play"].find((f) => path.startsWith(`${f}/`)) ?? "scripts";
  const biome = join(root, folder, "node_modules/.bin/biome");
  if (!existsSync(biome)) return;
  return complaint([process.execPath, biome, "check", "--write", "--colors=off", relative(folder, path)], join(root, folder));
}

/** The folder the file belongs to, this checkout or a worktree of an agent below it, and its path in there. */
export function placeOf(file: string): { root: string; path: string } {
  const path = relative(ROOT, file);
  const [worktree] = /^\.claude\/worktrees\/[^/]+/.exec(path) ?? [];
  const root = worktree === undefined ? ROOT : join(ROOT, worktree);
  return { root, path: relative(root, file) };
}

/** What is wrong with the file at `path` in `root`, which was just written; it may have been written anew, in its layout. */
export function saved(root: string, path: string): string | undefined {
  const file = join(root, path);
  if (path.startsWith("..") || /(^|\/)(node_modules|target|gen|tmp)\//.test(path) || !existsSync(file)) return;
  if (path.endsWith(".slg")) return slg(root, path);
  if (path.endsWith(".md")) return readFileSync(file, "utf8").includes("```slg") ? slg(root, path) : undefined;
  if (path.endsWith(".rs")) return path.startsWith("src/") ? rust(root, path) : undefined;
  if (path.endsWith(".ts")) return /^(scripts|editors|play|pocs\/[^/]+\/scripts)\//.test(path) ? script(root, path) : undefined;
  if (path.endsWith(".sh") || basename(dirname(path)) === "bin") {
    const [first = ""] = readFileSync(file, "utf8").split("\n", 1);
    return /^#!.*\b(ba)?sh$/.test(first) ? complaint(["shellcheck", "-x", path], root) : undefined;
  }
}

if (import.meta.main) {
  const event = await Bun.stdin.json();
  const file: unknown = event.tool_response?.filePath ?? event.tool_input?.file_path;
  const { root, path } = placeOf(typeof file === "string" ? file : ROOT);
  const wrong = saved(root, path);
  if (wrong) {
    console.error(`${path} is saved, and this is wrong with it:\n${wrong.slice(0, 4000)}`);
    process.exit(2); // shown to the agent, which goes on
  }
}
