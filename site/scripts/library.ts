// Every text that becomes a page: the Markdown of the repository, and a page for each diagnostic code, made of its row,
// its programs and its lesson.

import type { Entry } from "../src/index.ts";
import { addressOf, MESSAGES } from "./address.ts";
import { type Group, groups, read } from "./book.ts";
import { codes, codesOf, fileOfCode, listOf, pageOf } from "./errors.ts";
import type { Judge } from "./judge.ts";
import type { Lesson } from "./lessons.ts";
import type { Rendered } from "./markdown.ts";

/** The list of the lessons, a page of its own kind. */
export const LESSONS = "docs/learn/README.md";
const LIST = `${MESSAGES}/codes.md`;

export type Library = {
  /** By file; a code has one as if it had a file. */
  texts: Map<string, string>;
  documents: Group[];
  messages: Group[];
};

export async function library(judge: Judge): Promise<Library> {
  const texts = new Map<string, string>();
  const documents = groups();
  for (const file of [...documents.flatMap((g) => g.files), LESSONS]) texts.set(file, await read(file));
  const { list, lessons, files } = await codes();
  const all = codesOf(list);
  texts.set(LIST, listOf(list, all, files));
  for (const code of all) texts.set(fileOfCode(code.code), await pageOf(code, lessons, files, judge));
  return { texts, documents, messages: [{ name: "Messages", files: [LIST, ...all.map((c) => fileOfCode(c.code))] }] };
}

/** What the search reads. */
export function index(pages: ReadonlyMap<string, Rendered>, lessons: Lesson[]): Entry[] {
  const documents = [...pages].map(
    ([file, { title, sections }]): Entry => [addressOf(file), title, sections.map((s) => [s.id, s.title, s.text])],
  );
  const programs = lessons.map(
    ({ file, title, prose }): Entry => [
      addressOf(file),
      title,
      [["", title, prose.slice(prose.indexOf("\n")).replace(/\s+/g, " ").trim()]],
    ],
  );
  const playground: Entry = ["play/", "Playground", [["", "Playground", "Write a program, watch its laws break, send it as a link."]]];
  return [...documents, ...programs, playground];
}
