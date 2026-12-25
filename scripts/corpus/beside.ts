// Makes what a verb needs beside a program: one that differs from it a little, the same in a repository of git, a log of calls.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { type Beside, calls, changed, type Decl } from "./verbs.ts";

/**
 * What some verbs need beside a program ([`Beside`]), in `dir`. A program finds the libraries of its proof of concept beside its
 * directory, so both have to go along.
 */
export function beside(dir: string, program: string, files: string[], decls: Decl[]): Beside {
  const own = files.filter((f) => f.startsWith(`${program}/`) && f.endsWith(".slg"));
  const texts = own.map((f) => ({ f, text: readFileSync(join(ROOT, f), "utf8") }));
  const at = texts.findIndex(({ text }) => changed(text) !== undefined);
  const to = `${dir}/${program.replaceAll("/", "_")}`;
  const libs = files.filter((f) => f.startsWith(`${dirname(program)}/libs/`) && f.endsWith(".slg") && program.startsWith("pocs/"));
  const write = (dir: string, source: string, text = readFileSync(join(ROOT, source), "utf8")) => {
    const file = join(ROOT, dir, source);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  };
  rmSync(join(ROOT, to), { recursive: true, force: true });
  const out: Beside = {};
  const log = calls(decls);
  if (log !== undefined) {
    write(to, "calls.jsonl", log);
    out.log = `${to}/calls.jsonl`;
  }
  if (at < 0) return out;
  for (const dir of [`${to}/changed`, `${to}/repository`]) for (const f of libs) write(dir, f);
  for (const { f, text } of texts) write(`${to}/repository`, f, text);
  commit(join(ROOT, to, "repository"));
  for (const [i, { f, text }] of texts.entries()) {
    for (const dir of ["changed", "repository"]) write(`${to}/${dir}`, f, i === at ? changed(text) : text);
  }
  return { ...out, changed: `${to}/changed/${program}`, repository: `${to}/repository/${program}` };
}

/** Commits all that is in `dir`, by nobody and at no time; the first time it becomes a repository of git. */
export function commit(dir: string, message = "as it was"): void {
  const nobody = { NAME: "nobody", EMAIL: "nobody", DATE: "2000-01-01T00:00:00Z" };
  const by = Object.entries(nobody).flatMap(([key, v]) => [`GIT_AUTHOR_${key}`, `GIT_COMMITTER_${key}`].map((name) => [name, v]));
  const env = { PATH: process.env.PATH, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1", ...Object.fromEntries(by) };
  for (const args of [
    ["init", "-q"],
    ["add", "-A"],
    ["commit", "-q", "-m", message],
  ]) {
    const { exitCode, stderr } = Bun.spawnSync(["git", ...args], { cwd: dir, env });
    if (exitCode !== 0) throw new Error(`git ${args[0]} in ${dir}: ${stderr}`);
  }
}
