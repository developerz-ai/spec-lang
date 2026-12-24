// The ten programs of docs/learn, each a page: the comment on top is its text, the program is on a board.

import type { Program } from "../../play/src/page/board.ts";
import { addressOf, link, sourceOf } from "./address.ts";
import type { Assets } from "./assets.ts";
import { read } from "./book.ts";
import { toHtml } from "./html.ts";
import type { Judge } from "./judge.ts";
import type { Page } from "./layout.ts";
import { board } from "./live.ts";
import { type Around, render, withoutMarks } from "./markdown.ts";
import { snapshot } from "./snapshot.ts";

export type Lesson = {
  file: string;
  /** From 1. */
  number: number;
  title: string;
  /** What the comment says, as Markdown under a title. */
  prose: string;
  /** The program with its comment, and without it. */
  text: string;
  program: Program;
  /** Its first run is to be red: it says so to the gate. */
  red: boolean;
};

/** The lessons in the order of the table in docs/learn/README.md, which every one of them is in. */
export async function lessons(): Promise<Lesson[]> {
  const list = await read("docs/learn/README.md");
  const files = [...list.matchAll(/^\| \d+ \| \[`(\w+\.slg)`\]/gm)].map((m) => `docs/learn/${m[1]}`);
  if (files.length === 0) throw new Error("docs/learn/README.md lists no lesson");
  return Promise.all(files.map(async (file, i) => lesson(file, i + 1, await read(file))));
}

export function lesson(file: string, number: number, text: string): Lesson {
  const lines = text.split("\n");
  const end = lines.findIndex((l) => !l.startsWith("//"));
  const comment = lines.slice(0, end).map((l) => l.replace(/^\/\/ ?/, ""));
  const title = (comment[0] ?? "").replace(/^\d+\. /, "");
  const name = file.slice(file.lastIndexOf("/") + 1);
  return {
    file,
    number,
    title,
    prose: `# ${title}\n${comment.slice(1).map(indented).join("\n")}\n`,
    text: withoutMarks(text),
    program: { files: [{ path: name, text: withoutMarks(lines.slice(end).join("\n").trimStart()) }] },
    red: /\/\/~ F-/.test(text),
  };
}

/** Commands stand two spaces in, in a comment; Markdown wants four for them to stay lines. */
const indented = (line: string): string => line.replace(/^ {2}(?=\S)/, "    ");

/** All ten, the one of this page marked. */
function steps(from: string, all: Lesson[], here: Lesson): string {
  const item = (l: Lesson) =>
    `<li><a href="${link(from, addressOf(l.file))}"${l === here ? ' aria-current="page"' : ""}>${toHtml(l.title)}</a></li>`;
  return `<ol class="steps">${all.map(item).join("")}</ol>`;
}

function neighbours(from: string, all: Lesson[], { number }: Lesson): string {
  const to = (l: Lesson | undefined, rel: string) =>
    l ? `<a rel="${rel}" href="${link(from, addressOf(l.file))}">${toHtml(l.title)}</a>` : "<span></span>";
  const next = all[number];
  const last = `<a rel="next" href="${link(from, "learn/")}#after-the-ten">After the ten</a>`;
  return `<nav class="neighbours" aria-label="Before and after">${to(all[number - 2], "prev")}${next ? to(next, "next") : last}</nav>`;
}

/** The page of a lesson. Its program must be what it says of itself: red on purpose, or green. */
export async function lessonPage(lesson: Lesson, all: Lesson[], judge: Judge, around: Around, { live }: Assets): Promise<Page> {
  const address = addressOf(lesson.file);
  const drawn = await snapshot(judge, lesson.program);
  const should = lesson.red ? "red" : "runs";
  if (drawn.verdict.is !== should) throw new Error(`${lesson.file} should be "${should}", and is "${drawn.verdict.is}"`);
  const { html, description } = render(lesson.file, lesson.prose, around);
  return {
    address,
    title: lesson.title,
    description,
    body: `<main id="content" class="lesson">
<div class="opening">
${steps(address, all, lesson)}
<article class="prose">
<p class="number">${lesson.number} of ${all.length}</p>
${html}</article>
</div>
${board(lesson.program, drawn)}
${neighbours(address, all, lesson)}
</main>`,
    styles: [live.css],
    scripts: [live.js],
    source: { address: sourceOf(address, "slg"), type: "text/plain" },
  };
}
