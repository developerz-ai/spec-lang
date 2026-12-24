// A program that a README shows is one: each `slg` fence of the pages named is written to a file of its own, and
// `spec-lang test` finds nothing to say about it. Usage: bun scripts/docs/whole.ts <page>...
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { ROOT } from "../lib/files.ts";

export type Program = { line: number; source: string };

export const programs = (page: string): Program[] =>
  [...page.matchAll(/^```slg\n([\s\S]*?)^```$/gm)].map((m) => ({
    line: page.slice(0, m.index).split("\n").length,
    source: m[1] as string,
  }));

if (import.meta.main) {
  const pages = process.argv.slice(2);
  const tool = await toolchain(new Tree());
  const dir = mkdtempSync(join(tmpdir(), "whole-"));
  let [asked, red] = [0, 0];
  try {
    for (const page of pages) {
      for (const { line, source } of programs(readFileSync(join(ROOT, page), "utf8"))) {
        const file = join(dir, "main.slg");
        writeFileSync(file, source);
        const args = ["test", file, "--no-cache", "--no-mends", "--deny", "warnings"];
        const { exitCode, stdout, stderr } = Bun.spawnSync([tool, ...args], {
          cwd: ROOT,
          env: { ...process.env, SPEC_LANG_LIBS: join(ROOT, "libs") },
        });
        asked++;
        if (exitCode === 0) continue;
        red++;
        console.error(`${page}:${line}: this program is not green\n${stdout}${stderr}`);
      }
    }
  } finally {
    rmSync(dir, { recursive: true });
  }
  console.log(`whole: ${asked} programs in ${pages.length} pages, ${red} red`);
  process.exit(red > 0 ? 1 : 0);
}
