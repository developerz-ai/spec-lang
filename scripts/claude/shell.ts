// A shell command line as its simple commands, as far as a guard needs it: words with their quotes taken off, what is
// written to and read from, and whether a pipe feeds it. It expands nothing: `$X` and `*` outside of single quotes are
// told by `open`, since what they become is not known before the command runs.
export type Word = { text: string; open: boolean };
export type Simple = { words: Word[]; reads: boolean; writes: boolean };

/** The line without the bodies of its here-documents: they are data. */
function withoutHeredocs(line: string): string {
  const out: string[] = [];
  let ends: string[] = [];
  for (const row of line.split("\n")) {
    if (ends.length > 0) {
      if (row.trim() === ends[0]) ends = ends.slice(1);
      continue;
    }
    out.push(row);
    ends = [...row.matchAll(/<<-?\s*(["']?)([A-Za-z_]\w*)\1/g)].map(([, , end = ""]) => end);
  }
  return out.join("\n");
}

const TOKEN =
  /[ \t\r]*(?:(\n|&&|\|\||\|&?|;|&(?!>)|\(|\)|\{(?=\s)|\}(?=\s|;|$))|(\d*(?:>>?|<<?<?-?)(?:&\d|&-)?|&>>?)|((?:\\[\s\S]|"(?:\\[\s\S]|[^"\\])*"|'[^']*'|[^\s;&|()<>"'\\])+)|(.))/gy;

/** What stands in a word: `open` when the shell puts something else for a part of it. */
function word(raw: string): Word {
  let open = false;
  const text = raw.replace(/\\([\s\S])|"((?:\\[\s\S]|[^"\\])*)"|'([^']*)'|[^\\"']+/g, (all, escaped, double, single) => {
    if (escaped !== undefined) return escaped;
    if (single !== undefined) return single;
    if (double !== undefined) {
      if (/(^|[^\\])[$`]/.test(double)) open = true;
      return double.replace(/\\(["\\$`])/g, "$1");
    }
    if (/[*?$`]|\[/.test(all)) open = true;
    return all;
  });
  return { text, open };
}

/** Words that stand before a command and are none: `if`, `!`, `X=1`. */
const BEFORE = /^(if|then|elif|else|while|until|do|!|time|exec|command|nohup|sudo)$|^\w+=/;

export function simples(line: string): Simple[] {
  const all: Simple[] = [];
  let at: Simple = { words: [], reads: false, writes: false };
  const next = (fed: boolean) => {
    if (at.words.length > 0 || at.writes) all.push(at);
    at = { words: [], reads: fed, writes: false };
  };
  let redirects = false;
  for (const [, end, redirect, raw] of withoutHeredocs(line).replaceAll("\\\n", " ").matchAll(TOKEN)) {
    if (end !== undefined) next(end.startsWith("|") && end !== "||");
    else if (redirect !== undefined) {
      if (redirect.includes("<")) at.reads = true;
      else at.writes = true;
      redirects = !/&[\d-]$/.test(redirect);
      continue;
    } else if (raw !== undefined && !redirects && !(at.words.length === 0 && BEFORE.test(raw))) at.words.push(word(raw));
    redirects = false;
  }
  next(false);
  return all;
}
