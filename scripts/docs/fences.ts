// Every `slg` fence of README.md and docs/ is a program: by itself, or with the few lines around it that a comment above
// it holds, which a reader of the page does not see:
//
//   <!-- slg
//   type Invite(email: Text);
//   // sales/orders.slg
//   pub rule place() = {}
//   -->
//
// What follows a line that is a file's name stands in that file, another module of the program. Where every reader pays for
// the page, the lines are in a file of their own: `<!-- slg card.slg -->` is scripts/docs/around/card.slg.
// A fence that begins with `// vocab.slg` is a library, `example`, and what is around it a program that uses it.
// It has no error and its tests and laws pass. One that is there to show an error names its code, `<!-- slg E-OPEN -->`,
// and shows that one and no other. The larger programs of the design are bin/programs' own, and what `<!-- quote ..` says
// is a piece of a file runs where that file does.
// Usage: bun scripts/docs/fences.ts [--write] [document]...
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { type Reply, replyOf } from "../corpus/reply.ts";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";
import { isLarger, LIMIT, NO_ANSWER } from "../programs/board.ts";

/** How many fences of a document do not check yet. It only shrinks: `--write` lowers a number and never raises one. */
const KNOWN = "scripts/docs/fences.txt";
const WORK = join(ROOT, "tmp/fences");
const AT_ONCE = 4;

/** `line`: of the first line inside the fence. `shows`: the codes that it is there to show. */
export type Fence = { line: number; source: string; around: string; shows: string[] };

/** The `slg` fences of a document, each with the comment that stands right above it. */
export function fences(text: string, read = (file: string) => readFileSync(join(import.meta.dir, "around", file), "utf8")): Fence[] {
  const found: Fence[] = [];
  let [around, shows, isQuoted] = ["", [] as string[], false];
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] as string;
    const until = (end: (l: string) => boolean) => {
      const from = i + 1;
      while (++i < lines.length && !end(lines[i] as string));
      return lines.slice(from, i).join("\n");
    };
    const comment = /^<!-- slg\b([^>]*?)(-->)?$/.exec(line);
    if (comment) {
      const words = (comment[1] as string).split(/\s+/).filter(Boolean);
      shows = words.filter((w) => !w.endsWith(".slg"));
      around = [...words.filter((w) => w.endsWith(".slg")).map(read), comment[2] ? "" : until((l) => l === "-->")].join("");
    } else if (line.startsWith("```")) {
      const at = i + 2;
      const source = until((l) => l.startsWith("```"));
      if (line === "```slg" && !isQuoted) found.push({ line: at, source, around, shows });
      [around, shows, isQuoted] = ["", [], false];
    } else if (line.trim()) {
      isQuoted = line.startsWith("<!-- quote ");
      if (around || shows.length) throw new Error(`line ${i + 1}: a \`slg\` comment stands right above its fence`);
    }
  }
  return found;
}

/** A file name is a module name: this is one that no library has. */
const ITSELF = "main.slg";
const LIBS = "../libs";

/**
 * The program a fence is, by the paths of its files. What is around it stands behind it, so that every line of the fence
 * keeps its number.
 */
export function program({ source, around }: Fence): Map<string, string> {
  if (source.startsWith("// vocab.slg")) {
    const files = source.split(/^\/\/ (?=(?:vocab|contract|pretend)\.slg\b)/m).filter(Boolean);
    return new Map([[ITSELF, around], ...files.map((f) => [`${LIBS}/example/${f.slice(0, f.indexOf(".slg"))}.slg`, `// ${f}`] as const)]);
  }
  const [own = "", ...others] = around.split(/^\/\/ (?=(?:\w+\/)*\w+\.slg$)/m);
  const lines = own.split("\n");
  const uses = lines.filter((l) => l.startsWith("use ") && !source.includes(l));
  const text = `${uses.map((u) => `${u} `).join("")}${source}\n${lines.filter((l) => !l.startsWith("use ")).join("\n")}\n`;
  const files = others.map((o) => [o.slice(0, o.indexOf("\n")), o.slice(o.indexOf("\n") + 1)] as const);
  return new Map([[ITSELF, text], ...files]);
}

/** What is wrong with a fence, a line each; nothing when it is as it should be. */
export function wrong({ line, shows }: Pick<Fence, "line" | "shows">, reply: Reply | undefined): string[] {
  if (!reply) return [`${line}: ${NO_ANSWER}`];
  const errors = reply.diagnostics.filter((d) => d.severity !== "warning");
  const missed = shows.filter((code) => !errors.some((d) => d.code === code));
  return [
    ...errors.filter((d) => !shows.includes(d.code)).map((d) => `${line + (d.span?.start.line ?? 1) - 1}: ${d.code} ${d.message}`),
    ...missed.map((code) => `${line}: is there to show ${code} and does not`),
  ];
}

/** Which documents have more that is wrong than is known, and the numbers as they would be written. */
export function ratchet(known: Map<string, number>, now: Map<string, number>) {
  const worse = [...now].filter(([path, n]) => n > (known.get(path) ?? 0)).map(([path]) => path);
  const least = [...known].map(([path, n]) => [path, Math.min(n, now.get(path) ?? n)] as const);
  return { worse, least: new Map(least.filter(([, n]) => n > 0)) };
}

async function ask(binary: string, path: string, fence: Fence): Promise<string[]> {
  const all = join(WORK, `${path.replace(/\W/g, "-")}-${fence.line}`);
  const dir = join(all, "program");
  rmSync(all, { recursive: true, force: true });
  const files = program(fence);
  const isLibrary = [...files.keys()].some((f) => f.startsWith(LIBS));
  for (const [file, source] of files) {
    mkdirSync(dirname(join(dir, file)), { recursive: true });
    writeFileSync(join(dir, file), source);
  }
  const child = Bun.spawn(["timeout", `${LIMIT}`, binary, "test", dir, "--json"], {
    stdout: "pipe",
    stderr: "ignore",
    env: isLibrary ? { ...process.env, SPEC_LANG_LIBS: join(dir, LIBS) } : process.env,
  });
  return wrong(fence, replyOf(await new Response(child.stdout).text()));
}

async function main(args: string[]): Promise<number> {
  const { values, positionals } = parseArgs({ args, allowPositionals: true, options: { write: { type: "boolean", default: false } } });
  const all = ["README.md", ...new Bun.Glob("docs/**/*.md").scanSync(ROOT)].filter((path) => !isLarger(path)).sort();
  const unknown = positionals.find((path) => !all.includes(path));
  if (unknown) throw new Error(`${unknown}: README.md, or a document of docs/ that bin/programs does not run`);
  const paths = positionals.length ? positionals : all;
  const todo = paths.flatMap((path) => {
    try {
      return fences(readFileSync(join(ROOT, path), "utf8")).map((fence) => ({ path, fence, said: [] as string[] }));
    } catch (e) {
      throw new Error(`${path}: ${(e as Error).message}`);
    }
  });
  asked(todo.length, "slg fences");
  const binary = await toolchain(new Tree());
  const waiting = [...todo];
  const work = async () => {
    for (let next = waiting.shift(); next; next = waiting.shift()) next.said = await ask(binary, next.path, next.fence);
  };
  await Promise.all(Array.from({ length: AT_ONCE }, work));

  const now = new Map(paths.map((path) => [path, todo.filter((t) => t.path === path && t.said.length).length]));
  const lines = readFileSync(join(ROOT, KNOWN), "utf8").split("\n").filter(Boolean);
  const known = new Map(lines.map((l) => [l.split(" ")[0] as string, Number(l.split(" ")[1])]));
  const { worse, least } = ratchet(known, now);
  for (const { path, said } of todo) {
    if (positionals.length || worse.includes(path)) for (const s of said) console.error(`${path}:${s}`);
  }
  if (values.write) writeFileSync(join(ROOT, KNOWN), [...least].map(([path, n]) => `${path} ${n}\n`).join(""));
  const open = todo.filter((t) => t.said.length).length;
  console.log(`fences: ${todo.length - open} of ${todo.length} check, ${worse.length} documents have more that do not than ${KNOWN} knows`);
  return worse.length ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exit(await main(process.argv.slice(2)));
  } catch (e) {
    console.error(`fences: ${(e as Error).message}`);
    process.exit(1);
  }
}
