// Markdown to the markup of a page: links that lead to pages where there are pages and to the repository where there are
// none, the anchors the repository's own link check knows, and every program with what the interpreter said of it.

import { statSync } from "node:fs";
import { join, posix } from "node:path";
import { fences } from "../../scripts/docs/fences.ts";
import { ROOT } from "../../scripts/lib/files.ts";
import { anchor } from "../../scripts/lib/markdown.ts";
import { addressOf, link, REPOSITORY } from "./address.ts";
import { coloured } from "./colour.ts";
import { fromHtml, textOf, toHtml } from "./html.ts";
import type { Verdict } from "./judge.ts";

/** A diagnostic code: one word, which no line ends in the middle of. */
const CODE = /^[A-Z]-[A-Z]+(-[A-Z]+)*$/;

export type Heading = { level: number; id: string; html: string };

/** A heading and the text under it, for the search. */
export type Section = { id: string; title: string; text: string };

export type Rendered = { title: string; html: string; description: string; headings: Heading[]; sections: Section[]; images: string[] };

export type Around = {
  /** Every file that has a page. */
  pages: ReadonlySet<string>;
  /** By `keyOf`. */
  programs: ReadonlyMap<string, Known>;
};

/** A program is its text and what a comment puts around it: the same text may stand bare on one page and cut on another. */
export const keyOf = (source: string, around: string): string => `${withoutMarks(source).trim()}\n${around}`;

/** What the interpreter said of the program a fence shows, whether lines of it are left out there, and the fragment with
 * which the playground opens the whole of it. */
export type Known = { verdict: Exclude<Verdict, { is: "part" }>; isCut: boolean; fragment: string };

/** Text that no heading, code or table holds, up to this many characters, says what a page is about. */
const DESCRIPTION = 200;

/** What an author notes for the repository's own checks, from the start of a line on and outside of code, no reader sees. */
const withoutComments = (text: string): string =>
  text
    .split(/(^```[\s\S]*?^```)/m)
    .map((part, i) => (i % 2 === 1 ? part : part.replace(/^<!--[\s\S]*?-->\n?/gm, "")))
    .join("");

export function render(file: string, text: string, around: Around): Rendered {
  const from = addressOf(file);
  const headings: Heading[] = [];
  const images: string[] = [];
  const ids = new Map<string, number>();
  const arounds = Map.groupBy(fences(text), (fence) => withoutMarks(fence.source).trim());

  const heading = (html: string, level: number): string => {
    const base = anchor(textOf(html));
    const before = ids.get(base) ?? 0;
    ids.set(base, before + 1);
    const id = before === 0 ? base : `${base}-${before}`;
    headings.push({ level, id, html });
    if (level === 1) return `<h1 id="${id}">${html}</h1>\n`;
    return `<h${level} id="${id}">${html}<a class="here" href="#${id}" aria-label="Link to this section">#</a></h${level}>\n`;
  };
  const cell = (tag: string) => (html: string, meta?: { align?: string }) =>
    `<${tag}${meta?.align ? ` class="${meta.align}"` : ""}>${html}</${tag}>`;

  const html = Bun.markdown.render(withoutComments(text), {
    text: toHtml,
    html: (html) => html,
    heading: (html, { level }) => heading(html, level),
    paragraph: (html) => `<p>${html}</p>\n`,
    blockquote: (html) => `<blockquote>${html}</blockquote>\n`,
    list: (html, { ordered, start }) => (ordered ? `<ol${start === 1 ? "" : ` start="${start}"`}>${html}</ol>\n` : `<ul>${html}</ul>\n`),
    listItem: (html, { checked }) => `<li>${checked === undefined ? "" : checked ? "☑ " : "☐ "}${html}</li>\n`,
    hr: () => "<hr>\n",
    // A table wider than the page scrolls by itself, by keyboard too.
    table: (html) => `<div class="table" tabindex="0"><table>${html}</table></div>\n`,
    thead: (html) => `<thead>${html}</thead>`,
    tbody: (html) => `<tbody>${html}</tbody>`,
    tr: (html) => `<tr>${html}</tr>`,
    th: cell("th"),
    td: cell("td"),
    strong: (html) => `<strong>${html}</strong>`,
    emphasis: (html) => `<em>${html}</em>`,
    strikethrough: (html) => `<del>${html}</del>`,
    codespan: (html) => (CODE.test(html) ? `<code class="whole">${html}</code>` : `<code>${html}</code>`),
    code: (html, meta) => {
      const source = fromHtml(html);
      const known = () => around.programs.get(keyOf(source, arounds.get(withoutMarks(source).trim())?.shift()?.around ?? ""));
      return program(source, meta?.language, from, meta?.language === "slg" ? known() : undefined);
    },
    link: (html, { href, title }) =>
      `<a href="${toHtml(target(href, file, around.pages))}"${title ? ` title="${toHtml(title)}"` : ""}>${html}</a>`,
    image: (alt, { src }) => {
      if (/^[a-z]+:/i.test(src)) throw new Error(`${file}: the image ${src} is on another server`);
      const image = posix.normalize(posix.join(posix.dirname(file), src));
      images.push(image);
      return `<img src="${toHtml(link(from, image))}" alt="${toHtml(textOf(alt))}" loading="lazy">`;
    },
  });

  const title = headings.find((h) => h.level === 1);
  if (!title) throw new Error(`${file} has no title`);
  return { title: textOf(title.html), html, description: description(html), headings, sections: sections(html, headings), images };
}

/** What a line of a program got, written behind it: `x = 1; //~ says why`. */
const MARK = / *\/\/~ (.*)$/;

export const withoutMarks = (source: string): string => source.replace(new RegExp(MARK, "gm"), "");

/** A program, with a sign when it is a whole one, and under a marked line what it got. */
function program(source: string, language: string | undefined, from: string, known: Known | undefined): string {
  const marks = language === "slg" ? source.split("\n").map((line) => MARK.exec(line)?.[1]) : [];
  const lines = coloured(language === "slg" ? withoutMarks(source) : source, language).map((line, i) => {
    const mark = marks[i];
    return mark ? `<span class="marked">${line}</span>\n<span class="mark">${toHtml(mark)}</span>` : line;
  });
  const block = `<pre tabindex="0"><code>${lines.join("\n")}</code></pre>`;
  if (!known) return `<figure class="source">${block}</figure>\n`;
  return `<figure class="source">${block}<figcaption>${says(known, from)}</figcaption></figure>\n`;
}

/** What the toolchain says, with its names as code. */
const message = (text: string): string => toHtml(text).replace(/`([^`]+)`/g, "<code>$1</code>");

/** What became of a program when the site was built. */
export function says({ verdict, isCut, fragment }: Known, from: string): string {
  const runs = isCut ? "Runs, with lines around it that are not shown here" : "Runs";
  const play = `<a href="${toHtml(link(from, "play/") + fragment)}">Open ${isCut ? "all of it" : "it"} in the playground</a>`;
  switch (verdict.is) {
    case "runs": {
      const { checks } = verdict;
      const pass = checks === 0 ? "" : checks === 1 ? " Its check passes." : ` Its ${checks} checks pass.`;
      return `<span class="sign good">✓</span> ${runs}.${pass} ${play}`;
    }
    case "red": {
      const names = verdict.broken.map((name) => `<code>${toHtml(name)}</code>`).join(", ");
      return `<span class="sign bad">✗</span> ${runs}. ${names} ${verdict.broken.length === 1 ? "does" : "do"} not hold. ${play}`;
    }
    case "wrong": {
      const code = `<a href="${link(from, `errors/${verdict.code}`)}"><code class="whole">${verdict.code}</code></a>`;
      return `<span class="sign bad">✗</span> Here to show a mistake, ${code}: ${message(verdict.why)}. ${play}`;
    }
    case "refused":
      return `<span class="sign">–</span> The design; the toolchain does not run it yet: ${message(verdict.why)}`;
  }
}

/** Where a link of a Markdown file leads on the site. */
export function target(href: string, file: string, pages: ReadonlySet<string>): string {
  if (/^[a-z]+:/i.test(href)) return href;
  const [path = "", fragment] = href.split("#");
  const hash = fragment === undefined ? "" : `#${fragment}`;
  if (path === "") return hash;
  const to = posix.normalize(posix.join(posix.dirname(file), decodeURI(path))).replace(/\/$/, "");
  // The front page stands for the README of the repository, and has none of its parts.
  const isPartOfReadme = to === "README.md" && fragment !== undefined;
  const page = isPartOfReadme ? undefined : [to, posix.join(to, "README.md")].find((f) => pages.has(f));
  if (page) return link(addressOf(file), addressOf(page)) + hash;
  const folder = statSync(join(ROOT, to)).isDirectory();
  return `${REPOSITORY}/${folder ? "tree" : "blob"}/main/${encodeURI(to)}${hash}`;
}

function description(html: string): string {
  const prose = [...html.matchAll(/<p>([\s\S]*?)<\/p>/g)].map((m) =>
    textOf(m[1] ?? "")
      .replace(/\s+/g, " ")
      .trim(),
  );
  const text = prose.find((p) => p.length > 40) ?? prose[0] ?? "";
  if (text.length <= DESCRIPTION) return text;
  return `${text.slice(0, text.lastIndexOf(" ", DESCRIPTION - 1))}…`;
}

/** The text of a page, cut at its headings. Programs are left out: a search for a word of the language is for prose. */
function sections(html: string, headings: Heading[]): Section[] {
  const bare = html.replace(/<figure[\s\S]*?<\/figure>/g, "").replace(/<a class="here"[^>]*>#<\/a>/g, "");
  return bare
    .split(/<h[1-6] id="/)
    .slice(1)
    .map((part, i) => {
      const { id = "", html: title = "" } = headings[i] ?? {};
      const body = part.slice(part.search(/<\/h[1-6]>/) + "</h1>".length);
      return {
        id,
        title: textOf(title),
        text: textOf(body.replace(/<\/(p|li|td|th|tr)>/g, " "))
          .replace(/\s+/g, " ")
          .trim(),
      };
    });
}
