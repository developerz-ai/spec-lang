// Starts a proof of concept: pocs/<name>/ from template/, a small program that is green before a word of it is changed.
// Usage: bin/new-poc --help
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { parseArgs } from "node:util";
import { ROOT } from "../lib/files.ts";

const HELP = `Usage: bin/new-poc <name>
       bin/new-poc --try spec|apps

Writes pocs/<name>/: a small program with a rule, a state, a test and a law, its four printed backends (gen/), answers
known from outside (vectors/), mistakes for its checks to see (mistakes/), poc.json, and the gate (bin/check). It is green as written; the repository's bin/check and
CI find it by its folder. <name> is lower case words with a hyphen between them.

SPEC_LANG=<path> prints gen/ with that toolchain; without it bin/toolchain builds one when src/ has changed.

  --try   the template's own test: the same in tmp/new-poc-<part>/, then this part of its gate`;

const TEMPLATE = join(import.meta.dir, "template");
const NAME = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;

/** The template's word for itself, as the new POC writes it: `sample` in a path or a module, `Sample` in an app's name. */
export function renamed(text: string, name: string): string {
  const camel = name.replace(/(^|-)([a-z0-9])/g, (_, __, first: string) => first.toUpperCase());
  const module = name.replaceAll("-", "_");
  return text
    .replaceAll(/\bsample\b(?=[./]divisor)/g, module)
    .replaceAll(/\bsample\b/g, name)
    .replaceAll("Sample", camel);
}

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => (statSync(join(dir, f)).isDirectory() ? files(join(dir, f)) : [join(dir, f)]));
}

/** Writes the template to `dir`, which must not exist, under the name given. Of gen/ it holds only versions. */
export function write(dir: string, name: string): void {
  cpSync(TEMPLATE, dir, { recursive: true });
  for (const f of files(dir)) writeFileSync(f, renamed(readFileSync(f, "utf8"), name));
  renameSync(join(dir, "src/sample"), join(dir, "src", name.replaceAll("-", "_")));
  renameSync(join(dir, "bin/sample"), join(dir, "bin", name));
}

function run(dir: string, command: string[]): void {
  const { exitCode } = Bun.spawnSync(command, { cwd: dir, stdout: "inherit", stderr: "inherit" });
  if (exitCode !== 0) throw new Error(`${command.join(" ")} failed in ${relative(ROOT, dir)}`);
}

/** The program in the one layout under its new name, then its backends. */
function print(dir: string): void {
  run(dir, ["bash", "-c", '"$(../../bin/toolchain)" fmt src']);
  run(dir, ["bin/regen"]);
}

function main(): number {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { help: { type: "boolean", short: "h" }, try: { type: "string" } },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  if (values.try !== undefined) {
    if (values.try !== "spec" && values.try !== "apps") throw new Error(`--try ${values.try}: one of spec, apps`);
    const dir = join(ROOT, `tmp/new-poc-${values.try}`); // two folders deep, like pocs/<name>: its scripts look for the root from there
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(join(ROOT, "tmp"), { recursive: true });
    write(dir, "new-poc");
    print(dir);
    run(dir, ["bin/check", values.try]);
    if (values.try === "spec") run(dir, ["bin/check", "planted"]);
    return 0;
  }
  const [name = ""] = positionals;
  if (positionals.length !== 1 || !NAME.test(name)) {
    console.error(HELP);
    return 2;
  }
  const dir = join(ROOT, "pocs", name);
  if (existsSync(dir)) throw new Error(`pocs/${name} is there already`);
  write(dir, name);
  print(dir);
  console.log(`
pocs/${name} is ready. Next:
  write the program   pocs/${name}/src/, then pocs/${name}/bin/regen
  its gate            pocs/${name}/bin/check, or bin/check ${name} from the root
  its row             docs/pocs/README.md, which also says what findings.md holds`);
  return 0;
}

if (import.meta.main) {
  try {
    process.exit(main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/new-poc: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
