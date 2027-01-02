// A program that a README shows is one: each `slg` fence of the pages named is written to a file of its own, and
// `spec-lang test` finds nothing to say about it. Usage: bun scripts/docs/whole.ts <page>...
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";

export type Program = { line: number; source: string };

export const programs = (page: string): Program[] =>
  [...page.matchAll(/^```slg\n([\s\S]*?)^```$/gm)].map((m) => ({
    line: page.slice(0, m.index).split("\n").length,
    source: m[1] as string,
  }));

/** Libraries without a runtime: `spec-lang build` refuses the app that such a page shows, and `test` says so, rightly. */
const UNBUILT = ["libs/web/README.md"];

/** What `test` says of an app that names no language (`target_of` in src/crates/verbs/src/build.rs). */
const NO_LANGUAGE = "warning[E-NOTE-ARG]: an app says which language it is printed in, ";

/** The last line of a whole answer that has nothing against a program but that. */
const UNPRINTED = /^red: (\d+) warnings? (?:is|are) denied \(--deny warnings\): E-NOTE-ARG(?: \(\d+ times\))?$/;

/** Whether that is all that `test` has against a program of the page. */
export function isWell(page: string, exitCode: number | null, said: string): boolean {
  if (exitCode === 0 || !UNBUILT.includes(page)) return exitCode === 0;
  const denied = UNPRINTED.exec(said.trimEnd().split("\n").at(-1) ?? "")?.[1];
  const told = said.match(/\w+\[[EW]-[\w-]+\].*|\bFAIL\b/g) ?? [];
  return exitCode === 1 && told.length === Number(denied) && told.every((what) => what.startsWith(NO_LANGUAGE));
}

if (import.meta.main) {
  const pages = process.argv.slice(2);
  const all = pages.flatMap((page) => programs(readFileSync(join(ROOT, page), "utf8")).map((program) => ({ page, ...program })));
  asked(all.length, "programs of a README");
  const tool = await toolchain(new Tree());
  const dir = mkdtempSync(join(tmpdir(), "whole-"));
  let red = 0;
  try {
    for (const { page, line, source } of all) {
      const file = join(dir, "main.slg");
      writeFileSync(file, source);
      const args = ["test", file, "--no-cache", "--no-mends", "--deny", "warnings"];
      const { exitCode, stdout, stderr } = Bun.spawnSync([tool, ...args], {
        cwd: ROOT,
        env: { ...process.env, SPEC_LANG_LIBS: join(ROOT, "libs") },
      });
      if (isWell(page, exitCode, `${stdout}`)) continue;
      red++;
      console.error(`${page}:${line}: this program is not green\n${stdout}${stderr}`);
    }
  } finally {
    rmSync(dir, { recursive: true });
  }
  console.log(`whole: ${all.length} programs in ${pages.length} pages, ${red} red`);
  process.exit(red > 0 ? 1 : 0);
}
