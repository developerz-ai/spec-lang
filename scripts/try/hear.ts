// What GitHub says, heard once for every process of this machine: what one has asked a moment ago, another reads from a file.
// The questions of an hour are counted for a login, and up to ten agents wait for the same runs.
import { appendFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { readJson, writeJson } from "../lib/json.ts";
import { ask } from "../pr/gh.ts";

/** The folder that they share; without one, each asks for itself. */
export const shared: { dir?: string } = {};

/** `at`: when it was asked; `tag`: what GitHub calls the answer, and asked with it, it says whether there is another one. */
type Heard = { at: number; tag: string; body: string };

/** So long what nobody asks any more is kept, and the lists of what was asked. */
const KEPT_MS = 24 * 60 * 60_000;

/** The answer to `path`; one that is younger than `age` will do. */
export async function hear(path: string, age = 0): Promise<string> {
  const { dir } = shared;
  const file = dir && join(dir, `${Bun.hash(`${process.env.GH_REPO} ${path}`).toString(16)}.json`);
  const before = file ? readJson<Heard>(file) : undefined;
  if (before && Date.now() - before.at < age) return before.body;
  const now = await news(path, before);
  if (dir && file) {
    // Of two that ask at once, the one that asked last has the last word.
    if (!((readJson<Heard>(file)?.at ?? 0) > now.at)) writeJson(file, now);
    note(dir, now.body === before?.body ? "same" : "new", path);
  }
  return now.body;
}

/** GitHub does not count a question that it answers with 304, "nothing new". */
async function news(path: string, before?: Heard): Promise<Heard> {
  const at = Date.now();
  try {
    const answer = await ask("api", "-i", ...(before?.tag ? ["-H", `If-None-Match: ${before.tag}`] : []), path);
    const [head = ""] = answer.split(/\r?\n\r?\n/, 1);
    return { at, tag: /^etag: (.+?)\r?$/im.exec(head)?.[1] ?? "", body: answer.slice(head.length).trim() };
  } catch (e) {
    if (before && /HTTP 304/.test((e as Error).message)) return { ...before, at };
    throw e;
  }
}

/** A line for every question, in a file for each day: GitHub's own count is of all that uses the login. */
function note(dir: string, said: string, path: string): void {
  const old = (name: string): boolean =>
    (statSync(join(dir, name), { throwIfNoEntry: false })?.mtimeMs ?? Date.now()) < Date.now() - KEPT_MS;
  const now = new Date().toISOString();
  appendFileSync(join(dir, `asked-${now.slice(0, 10)}.log`), `${now} ${process.pid} ${said} ${path}\n`);
  for (const name of readdirSync(dir).filter(old)) rmSync(join(dir, name), { force: true });
}
