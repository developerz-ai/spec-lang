// What a page quotes is what is there now: the output of a command, and a piece of a file. Two forms:
//
//   ```console                               each line `$ spec-lang ..` with all it prints, run from the repository root
//   <!-- quote <file> "<first>" "<last>" --> before a fence that holds the lines of <file> from the first one with the
//                                            text <first> to the next that is <last>, both at the same indentation
//
// A command is a verb that only reads, and plain words: no shell ever sees it, since whoever changes a page would else say
// what the gate runs. How long it took may differ. Usage: bun scripts/docs/quotes.ts [--write] <page>...
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";

/** Where the text of a quote comes from: `run` the tool with these arguments, `read` a file. */
export type Source = { run: (args: string[]) => string; read: (file: string) => string };
/** `quotes`: how many the page has. */
export type Renewed = { text: string; stale: { line: number; what: string }[]; quotes: number };

const FENCE = /^```(\S*)\n([\s\S]*?)^```$/gm;
const QUOTE = /<!-- quote (\S+) "(.+)" "(.+)" -->\n+$/;
const COMMAND = "$ spec-lang ";
/** The verbs that write nothing. */
const VERBS = ["ask", "edges", "explain", "prove", "run", "story", "test", "view"];

/** The page with every quote as its source has it now, and which ones were not. */
export function renew(page: string, from: Source): Renewed {
  const stale: Renewed["stale"] = [];
  let quotes = 0;
  const text = page.replace(FENCE, (fence, language: string, body: string, at: number) => {
    const quote = QUOTE.exec(page.slice(0, at));
    if (language === "console" || quote) quotes++;
    const now = language === "console" ? said(body, from) : quote ? piece(quote, from) : body;
    if (untimed(now) === untimed(body)) return fence;
    const line = page.slice(0, at).split("\n").length;
    stale.push({ line, what: quote ? (quote[1] as string) : (body.split("\n", 1)[0] as string) });
    return `\`\`\`${language}\n${now}\`\`\``;
  });
  return { text, stale, quotes };
}

/** The files a page quotes. */
export const quoted = (page: string): string[] => [...page.matchAll(/<!-- quote (\S+) /g)].map((m) => m[1] as string);

const untimed = (text: string): string => text.replace(/ in \d+\.\d+s$/gm, " in 0s");

function said(body: string, { run }: Source): string {
  const commands = body.split("\n").filter((line) => line.startsWith("$ "));
  const other = commands.find((c) => !c.startsWith(COMMAND));
  if (other !== undefined || !body.startsWith(COMMAND))
    throw new Error(`a console fence begins with "${COMMAND}..", not with: ${other ?? body}`);
  return commands.map((c) => `${c}\n${run(argumentsOf(c)).trimEnd()}\n`).join("");
}

/** What stands behind `$ spec-lang `, word by word, as a shell would give it to the tool when nothing in it is the shell's. */
function argumentsOf(command: string): string[] {
  const args = command.slice(COMMAND.length).trim().split(/ +/);
  if (!VERBS.includes(args[0] as string)) throw new Error(`${command}: a page quotes one of ${VERBS.join(", ")}`);
  const odd = args.find((a) => !/^[\w./:=@,+-]+$/.test(a));
  if (odd !== undefined) throw new Error(`${command}: "${odd}" is no plain word, and no shell reads this`);
  return args;
}

function piece([, file = "", first = "", last = ""]: RegExpExecArray, { read }: Source): string {
  const lines = read(file).split("\n");
  const start = lines.findIndex((l) => l.includes(first));
  if (start < 0) throw new Error(`${file} has no line with "${first}"`);
  const indent = /^\s*/.exec(lines[start] as string)?.[0] ?? "";
  const end = lines.indexOf(indent + last, start);
  if (end < 0) throw new Error(`${file}: after "${first}" no line is "${last}" at its indentation`);
  return lines
    .slice(start, end + 1)
    .map((l) => `${l.startsWith(indent) ? l.slice(indent.length) : l}\n`)
    .join("");
}

/** The tool as somebody has it who runs it for the first time: nothing is kept of earlier runs. */
async function withTool<T>(use: (source: Source) => T): Promise<T> {
  const dir = mkdtempSync(join(tmpdir(), "quotes-"));
  try {
    const tool = await toolchain(new Tree());
    const env = { ...process.env, SPEC_LANG_CACHE: join(dir, "cache") };
    const run = (args: string[]) => {
      // Both streams into one file, in the order they were written, as a terminal shows them.
      const screen = join(dir, "screen");
      const out = openSync(screen, "w");
      const { exitCode } = Bun.spawnSync([tool, ...args], { cwd: ROOT, env, stdin: "ignore", stdout: out, stderr: out });
      closeSync(out);
      const said = readFileSync(screen, "utf8");
      // 1 is an answer: a check that is red.
      if (exitCode !== 0 && exitCode !== 1) throw new Error(`spec-lang ${args.join(" ")}: exit ${exitCode}\n${said}`);
      return said;
    };
    return use({ run, read: (file) => readFileSync(join(ROOT, file), "utf8") });
  } finally {
    rmSync(dir, { recursive: true });
  }
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: { write: { type: "boolean" } } });
  if (positionals.length === 0) {
    console.error("Usage: bun scripts/docs/quotes.ts [--write] <page>...");
    process.exit(2);
  }
  let all = 0;
  const red = await withTool((source) =>
    positionals.flatMap((page) => {
      const { text, stale, quotes } = renew(readFileSync(join(ROOT, page), "utf8"), source);
      if (quotes === 0) throw new Error(`${page} quotes nothing`);
      all += quotes;
      if (values.write) writeFileSync(join(ROOT, page), text);
      return stale.map(({ line, what }) => `${page}:${line}: ${values.write ? "renewed" : "not what is there now"}: ${what}`);
    }),
  );
  for (const r of red) console.error(r);
  if (red.length > 0 && !values.write) console.error(`mend: bun scripts/docs/quotes.ts --write ${positionals.join(" ")}`);
  asked(all, "quotes");
  console.log(`quotes: ${positionals.length} pages, ${red.length} ${values.write ? "renewed" : "stale"}`);
  process.exit(red.length > 0 && !values.write ? 1 : 0);
}
