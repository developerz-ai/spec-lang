// Is the gate that a printed project brings along red when something is wrong with the project, and does it say where?
// Prints an app and a program without one, sees both green, then plants the faults of faults.ts in them, one at a time.
// Usage: bun scripts/printed/run.ts <ts|ruby|rust|cpp>... [--only part of a name]
// Exit 0 when each fault was seen and named, 1 otherwise, 2 on usage.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { areLanguages, type Edit, type Fault, LANGUAGES, type Language, named } from "./faults.ts";
import { settled } from "./settled.ts";

const GATES = { app: "bin/check", program: "bin/test" };

/** The text with the edit in it; one that has no place, or several, plants nothing that anybody meant. */
export function edited(text: string, edit: Extract<Edit, { from: unknown }>): string {
  const { file, from, to } = edit;
  const found = typeof from === "string" ? text.split(from).length - 1 : [...text.matchAll(new RegExp(from, "g"))].length;
  if (found !== 1) throw new Error(`its text stands ${found} times in ${file}, not once: ${from}`);
  return text.replace(from, () => to);
}

/** Plants a fault in a project and gives what puts everything back as it was. */
function plant(dir: string, edits: Edit[]): () => void {
  const were = new Map<string, string>();
  for (const edit of edits) {
    const path = join(dir, edit.file);
    const text = readFileSync(path, "utf8");
    if (!were.has(path)) were.set(path, text);
    if ("from" in edit) writeFileSync(path, edited(text, edit));
    else rmSync(path);
  }
  // `writeFileSync` keeps the mode of a file that is there; one that was gone is a source, which needs none.
  return () => were.forEach((text, path) => void writeFileSync(path, text));
}

type Gate = { code: number; said: string };

async function gate(dir: string, of: Fault["of"]): Promise<Gate> {
  const child = Bun.spawn([join(dir, GATES[of])], { cwd: dir, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  return { code, said: `${out}${err}` };
}

/** What is wrong with the answer of a gate to a fault, or undefined when it saw it and says where. */
export function missed({ code, said }: Gate, says: string): string | undefined {
  if (code === 0) return "the gate is green";
  return said.includes(says) ? undefined : `the gate ends with ${code} and does not say \`${says}\``;
}

async function print(slg: string, lang: string, { app }: Language, into: string): Promise<void> {
  const app_ = ["src/corpus/app-store", "--app", app, "--out", join(into, "app")];
  const program = ["src/corpus/f02-sums", "--target", lang, "--tests", "--out", join(into, "program")];
  for (const args of [app_, program]) {
    const built = Bun.spawnSync([slg, "build", ...args], { cwd: ROOT, stdout: "pipe", stderr: "pipe" });
    if (!built.success) throw new Error(`${lang}: ${built.stderr}`);
  }
}

/** Asks one language; gives the names of the faults that were not seen. */
async function ask(slg: string, lang: string, only: string, work: string): Promise<{ all: number; unseen: string[] }> {
  const language = LANGUAGES[lang] as Language;
  const dir = join(work, lang);
  await print(slg, lang, language, dir);
  for (const of of ["app", "program"] as const) {
    const { code, said } = await gate(join(dir, of), of);
    if (code !== 0) throw new Error(`${lang}: ${GATES[of]} of a project with nothing wrong ends with ${code}\n${said}`);
  }
  const faults = named(lang, only);
  const unseen: string[] = [];
  for (const fault of faults) {
    const at = join(dir, fault.of);
    const back = plant(at, fault.edits);
    const answer = await gate(at, fault.of);
    back();
    const why = missed(answer, fault.says);
    console.log(`${why === undefined ? "✔" : "✗"} ${lang}, ${GATES[fault.of]}: ${fault.name}${why === undefined ? "" : `: ${why}`}`);
    if (why === undefined) continue;
    unseen.push(`${lang}: ${fault.name}`);
    console.log(
      answer.said
        .split("\n")
        .slice(-20)
        .map((l) => `    ${l}`)
        .join("\n"),
    );
  }
  return { all: faults.length, unseen };
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ options: { only: { type: "string", default: "" } }, allowPositionals: true });
  if (!areLanguages(positionals)) {
    console.error(`usage: bun scripts/printed/run.ts <${Object.keys(LANGUAGES).join("|")}>..., each once [--only part of a name]`);
    process.exit(2);
  }
  // Before minutes of printing and building for nothing.
  if (positionals.every((lang) => named(lang, values.only).length === 0))
    throw new Error(`nothing asked: there were no faults with ${JSON.stringify(values.only)} in the name`);
  const built = Bun.spawnSync([join(ROOT, "bin/toolchain")]);
  if (!built.success) throw new Error(built.stderr.toString());
  const work = mkdtempSync(join(tmpdir(), "printed-"));
  try {
    // A language builds in folders of its own, and waits for its tools more than it computes.
    const slg = built.stdout.toString().trim();
    const answers = await settled(positionals.map((lang) => ask(slg, lang, values.only, work)));
    const [all, unseen] = [answers.reduce((n, a) => n + a.all, 0), answers.flatMap((a) => a.unseen)];
    asked(all, "faults in printed projects");
    console.log(`seen: ${all - unseen.length} of ${all}`);
    if (unseen.length > 0) console.error(`not seen: ${unseen.join("; ")}`);
    process.exitCode = unseen.length > 0 ? 1 : 0;
  } finally {
    rmSync(work, { recursive: true });
  }
}
