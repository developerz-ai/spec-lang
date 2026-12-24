// A page made from Markdown: the sidebar, the text, and what is on the page.

import { addressOf, link } from "./address.ts";
import type { Group } from "./book.ts";
import { toHtml } from "./html.ts";
import type { Rendered } from "./markdown.ts";

export type Titles = ReadonlyMap<string, string>;

/** The number a design document or a decision has in its file name, for the margin. */
const numberOf = (file: string): string => /\/0*(\d+)-[^/]*(?:\.md|\/README\.md)$/.exec(file)?.[1] ?? "";

/** `pocs/chess/findings.md` in a list of titles, some of which are the same word. */
function nameOf(file: string, titles: Titles): string {
  const title = (titles.get(file) ?? file).replace(/^\d+[.:]? /, "");
  const poc = /^pocs\/([^/]+)\/(?!README)/.exec(file)?.[1];
  return poc && !title.toLowerCase().includes(poc) ? `${poc}: ${title}` : title;
}

export function sidebar(file: string, groups: Group[], titles: Titles): string {
  const from = addressOf(file);
  const item = (f: string) =>
    `<li><i>${numberOf(f)}</i><a href="${link(from, addressOf(f))}"${f === file ? ' aria-current="page"' : ""}>${toHtml(nameOf(f, titles))}</a></li>`;
  const group = ({ name, files }: Group) =>
    `<details${files.includes(file) ? " open" : ""}><summary>${toHtml(name)}</summary><ol>${files.map(item).join("")}</ol></details>`;
  return `<nav class="shelf" aria-label="All documents">${groups.map(group).join("\n")}</nav>`;
}

/** The page's own headings; nothing for a page that has hardly any. */
function contents({ headings }: Rendered): string {
  const own = headings.filter((h) => h.level === 2);
  if (own.length < 3) return "";
  const items = own.map((h) => `<li><a href="#${h.id}">${h.html}</a></li>`);
  return `<nav class="contents" aria-label="On this page"><h2>On this page</h2><ol>${items.join("")}</ol></nav>`;
}

/** The page before and the page after, in the order of the sidebar. */
function neighbours(file: string, groups: Group[], titles: Titles): string {
  const all = groups.flatMap((g) => g.files);
  const at = all.indexOf(file);
  if (at === -1) return "";
  const to = (f: string | undefined, rel: string) =>
    f ? `<a rel="${rel}" href="${link(addressOf(file), addressOf(f))}">${toHtml(nameOf(f, titles))}</a>` : "<span></span>";
  return `<nav class="neighbours" aria-label="Before and after">${to(all[at - 1], "prev")}${to(all[at + 1], "next")}</nav>`;
}

export function document(file: string, page: Rendered, groups: Group[], titles: Titles): string {
  return `<div class="book">
${sidebar(file, groups, titles)}
<main id="content" class="prose">
<article>
${page.html}</article>
${neighbours(file, groups, titles)}
</main>
${contents(page)}
</div>`;
}
