// Known answers as command-line transcripts: what a program is asked, and every byte it must answer.
//
//   # from: <where the answers are known from>     at least once per file, before the first case
//   # case: <name>                                 starts in a new empty folder
//   $ ["gcd", "1071", "462"]                       run the program with these arguments (a JSON array)
//   < text                                         a line of standard input for the next run
//   > text                                         the next line of standard output; none means it must be empty
//   ! text                                         the next line of standard error; likewise
//   ? 1                                            the exit code; absent means 0
//
// `<j`, `>j` and `!j` take the text as a JSON string, and add no newline to it on standard input. Every other line that
// starts with `#` is a comment.

export type Run = { line: number; args: string[]; stdin: string; stdout: string; stderr: string; exit: number };
export type Case = { file: string; line: number; name: string; runs: Run[] };

export function parseTranscript(file: string, source: string): Case[] {
  const cases: Case[] = [];
  let from = false;
  let stdin = "";
  for (const [i, raw] of source.split("\n").entries()) {
    const refuse = (why: string): Error => new Error(`${file}:${i + 1}: ${why}`);
    if (raw.startsWith("# from:")) from ||= raw.slice(7).trim() !== "";
    if (raw.startsWith("# case:")) {
      if (!from) throw refuse("no `# from:` line says where these answers are known from");
      if (stdin !== "") throw refuse("standard input without a run");
      cases.push({ file, line: i + 1, name: raw.slice(7).trim(), runs: [] });
    }
    if (raw === "" || raw.startsWith("#")) continue;

    const [, sigil = "", json, rest = ""] = /^([$<>!?])(j?)(?: (.*))?$/.exec(raw) ?? [];
    const current = cases.at(-1);
    if (sigil === "" || (json && !"<>!".includes(sigil))) throw refuse(`cannot read ${JSON.stringify(raw)}`);
    if (!current) throw refuse("a step before the first `# case:`");
    const text = json ? jsonText(rest, refuse) : rest;
    if (sigil === "<") {
      stdin += json ? text : `${text}\n`;
      continue;
    }
    if (sigil === "$") {
      current.runs.push({ line: i + 1, args: jsonArguments(rest, refuse), stdin, stdout: "", stderr: "", exit: 0 });
      stdin = "";
      continue;
    }
    const run = current.runs.at(-1);
    if (!run || stdin !== "") throw refuse("an answer without a run before it");
    if (sigil === ">") run.stdout += `${text}\n`;
    else if (sigil === "!") run.stderr += `${text}\n`;
    else if (/^\d+$/.test(rest)) run.exit = Number(rest);
    else throw refuse("an exit code is a whole number");
  }
  if (stdin !== "") throw new Error(`${file}: standard input without a run`);
  const empty = cases.find((c) => c.runs.length === 0);
  if (empty) throw new Error(`${file}:${empty.line}: the case runs nothing`);
  return cases;
}

function parsed(rest: string, refuse: (why: string) => Error): unknown {
  try {
    return JSON.parse(rest);
  } catch {
    throw refuse(`not JSON: ${rest}`);
  }
}

function jsonText(rest: string, refuse: (why: string) => Error): string {
  const value = parsed(rest, refuse);
  if (typeof value !== "string") throw refuse("a JSON string is needed here");
  return value;
}

function jsonArguments(rest: string, refuse: (why: string) => Error): string[] {
  const value = parsed(rest, refuse);
  if (!Array.isArray(value) || !value.every((a) => typeof a === "string")) throw refuse("$ needs a JSON array of strings");
  return value;
}
