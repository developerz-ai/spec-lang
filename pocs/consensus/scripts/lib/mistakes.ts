// The planted mistakes of mistakes/: each a program with one line of src/ changed, printed by the toolchain like any other.
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Program } from "./replay.ts";

export const POC = join(import.meta.dir, "../..");

export type Mistake = {
  name: string;
  /** What the program does wrong. */
  about: string;
  /** Where the literature says how it is right. */
  known: string;
  file: string;
  from: string;
  to: string;
  /** The law that its history breaks. */
  law: string;
};

/** Those with a history. The table has some more, of what no law of figure 3 is about. */
export const mistakes: Mistake[] = (JSON.parse(readFileSync(join(POC, "mistakes/table.json"), "utf8")) as Mistake[]).filter((m) => m.law);

/** The history that shows a mistake, one step a line; `#` begins a comment. */
export const history = (name: string): string => readFileSync(join(POC, "mistakes", `${name}.txt`), "utf8");

/** What a law of laws.slg says, in the paper's words. */
export function lawText(name: string): string {
  const source = readFileSync(join(POC, "src/raft/laws.slg"), "utf8");
  const said = new RegExp(`@why\\("([^"]*)"\\)\\nlaw ${name}\\(`).exec(source)?.[1];
  if (said === undefined) throw new Error(`laws.slg has no law ${name} with a @why`);
  return said;
}

/** The program with a mistake planted, printed as TypeScript. Its folder is gone once its modules are loaded. */
export async function planted(m: Mistake): Promise<Program> {
  const dir = mkdtempSync(join(tmpdir(), `raft-${m.name}-`));
  try {
    return await load(plant(m, dir));
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/** Writes it into `dir`; gives the folder of its modules. */
function plant(m: Mistake, dir: string): string {
  const src = join(dir, "src");
  cpSync(join(POC, "src"), src, { recursive: true });
  cpSync(join(POC, "libs"), join(dir, "libs"), { recursive: true });
  const file = join(src, m.file);
  const text = readFileSync(file, "utf8");
  const parts = text.split(m.from);
  if (parts.length !== 2) throw new Error(`${m.name}: ${JSON.stringify(m.from)} stands ${parts.length - 1} times in ${m.file}, not once`);
  writeFileSync(file, parts.join(m.to));
  run([toolchain(), "build", src, "--app", "RaftBun", "--out", join(dir, "out")]);
  return join(dir, "out/src/raft");
}

/** The printed program itself, or the one in a folder. */
export async function load(dir = join(POC, "gen/bun/src/raft")): Promise<Program> {
  if (!existsSync(dir)) throw new Error(`${dir} is not printed: run bin/regen`);
  const [cluster, laws, wire] = await Promise.all(["cluster", "laws", "wire"].map((m) => import(join(dir, `${m}.ts`))));
  return { cluster, laws, wire };
}

let compiler: string | undefined;
function toolchain(): string {
  compiler ??= run([join(POC, "../../bin/toolchain")]).trim();
  return compiler;
}

function run(command: string[]): string {
  const { exitCode, stdout, stderr } = Bun.spawnSync(command);
  if (exitCode !== 0) throw new Error(`${command.join(" ")}: ${stderr}${stdout}`);
  return stdout.toString();
}
