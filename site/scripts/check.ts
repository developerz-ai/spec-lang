// What must be true of dist/ as a whole: `bun scripts/check.ts`. No link leads nowhere, nothing comes from another
// server, every page has what a page needs, and none is heavier than its budget.

import { join } from "node:path";
import { asked } from "../../scripts/lib/asked.ts";
import { links } from "../../scripts/lib/markdown.ts";
import { SITE } from "./address.ts";
import { LICENSES } from "./layout.ts";

const DIST = join(import.meta.dir, "../dist");

/** In kB, gzipped as a server sends them: a page with everything it loads by itself. With a board, nine tenths of it are
 * the interpreter, which arrives after the page can be read: 1,927 on 2026-12-25 and 2,125 a day later, 2,023 of it the
 * language's own code and the rest `core` and the libraries. There is room for a few hundredths more: what this finds is a
 * picture, a font or a library that nobody meant to send. `wasm-opt -Os` takes off 30 in three minutes, so it is not asked. */
const BUDGET: [address: RegExp, most: number][] = [
  [/^$|^play\/$|^learn\/\w+$/, 2300],
  [/./, 260],
];
/** What the search fetches when somebody turns to it, in kB. */
const INDEX_BUDGET = 550;

type Element = { tag: string; attributes: Map<string, string> };
type Html = { elements: Element[]; ids: Set<string>; title: string };

const files = new Map<string, Bun.BunFile>();
for (const name of new Bun.Glob("**/*").scanSync(DIST)) files.set(name, Bun.file(join(DIST, name)));

const wrong: string[] = [];
const pages = new Map<string, Html>();
for (const [name, file] of files) if (name.endsWith(".html")) pages.set(name, parse(await file.text()));

function parse(text: string): Html {
  const html: Html = { elements: [], ids: new Set(), title: "" };
  new HTMLRewriter()
    .on("*", {
      element(e) {
        const attributes = new Map([...e.attributes].map(([k = "", v = ""]) => [k, v]));
        html.elements.push({ tag: e.tagName, attributes });
        const id = attributes.get("id");
        if (id === undefined) return;
        if (html.ids.has(id)) html.elements.push({ tag: "twice", attributes: new Map([["id", id]]) });
        html.ids.add(id);
      },
    })
    .on("title", {
      text(t) {
        html.title += t.text;
      },
    })
    .transform(text);
  return html;
}

/** The file that answers a path of the site, or nothing. */
function answers(path: string): string | undefined {
  if (path === "" || path.endsWith("/")) return files.has(`${path}index.html`) ? `${path}index.html` : undefined;
  return [path, `${path}.html`].find((f) => files.has(f));
}

/** What an element makes the browser fetch by itself. */
function loads({ tag, attributes }: Element): string | undefined {
  if (tag === "script" || tag === "img" || tag === "iframe" || tag === "source") return attributes.get("src");
  const rel = attributes.get("rel");
  return tag === "link" && (rel === "stylesheet" || rel === "icon" || rel === "preload") ? attributes.get("href") : undefined;
}

const sizes = new Map<string, number>();
async function weight(name: string): Promise<number> {
  const known = sizes.get(name);
  if (known !== undefined) return known;
  const bytes = await files.get(name)?.bytes();
  if (!bytes) throw new Error(`no ${name} in dist`);
  const size = /\.(gz|woff2|png)$/.test(name) ? bytes.length : Bun.gzipSync(bytes).length;
  sizes.set(name, size);
  return size;
}

for (const name of ["index.html", "404.html", "llms.txt"]) if (!files.has(name)) wrong.push(`${name} is not in dist/`);
for (const { target, line } of links((await files.get("llms.txt")?.text()) ?? "")) {
  if (!/^[a-z]+:/i.test(target) && !files.has(target)) wrong.push(`llms.txt:${line}: ${target} leads nowhere`);
}

const heaviest: { name: string; size: number }[] = [];
let held = 0;
for (const [name, html] of pages) {
  const page = name.replace(/index\.html$|\.html$/, "");
  const missing = name === "404.html";
  const base = missing ? SITE : SITE + page;
  const own = new Set<string>([name]);
  const leads = new Set<string>();
  for (const element of html.elements) {
    const { tag, attributes } = element;
    const loaded = loads(element);
    const href = loaded ?? (tag === "a" || tag === "link" ? attributes.get("href") : undefined);
    if (tag === "twice") wrong.push(`${name}: the id ${attributes.get("id")} is there twice`);
    if (tag === "img" && !attributes.has("alt")) wrong.push(`${name}: a picture without words for it`);
    if (href === undefined || href.startsWith("data:")) continue;
    const to = new URL(href, base);
    if (!to.href.startsWith(SITE)) {
      if (loaded !== undefined) wrong.push(`${name}: it loads ${href} from another server`);
      continue;
    }
    held++;
    const path = decodeURI(to.pathname.slice(new URL(SITE).pathname.length));
    const file = answers(path);
    if (!file) wrong.push(`${name}: ${href} leads nowhere`);
    else (loaded === undefined ? leads : own).add(file);
    const fragment = decodeURIComponent(to.hash.slice(1));
    const target = file ? pages.get(file) : undefined;
    // The playground reads its fragment itself.
    if (fragment && target && file !== "play/index.html" && !target.ids.has(fragment))
      wrong.push(`${name}: ${href} names no part of ${file}`);
  }
  // Each page brings the fonts, and some the interpreter: work of others that asks for its notice.
  if (!leads.has(LICENSES)) wrong.push(`${name}: no link to ${LICENSES}`);
  if (html.title.trim() === "") wrong.push(`${name}: no title`);
  const has = (tag: string, key: string, value: string) => html.elements.some((e) => e.tag === tag && e.attributes.get(key) === value);
  if (!has("meta", "name", "description")) wrong.push(`${name}: no description`);
  if (!missing && !has("link", "rel", "canonical")) wrong.push(`${name}: no canonical address`);
  if (html.elements.filter((e) => e.tag === "h1").length !== 1) wrong.push(`${name}: not one h1`);

  // A script names what it fetches: the fonts of a style sheet, the interpreter and the worker.
  for (const part of [...own].filter((f) => /\.(css|js)$/.test(f))) {
    const text = (await files.get(part)?.text()) ?? "";
    for (const [, named] of text.matchAll(/["(]([\w-]+\.[0-9a-f]{10}\.(?:woff2|js|wasm\.gz))[")]/g)) own.add(`assets/${named}`);
  }
  const size = (await Promise.all([...own].map(weight))).reduce((a, b) => a + b, 0) / 1000;
  const most = BUDGET.find(([address]) => address.test(page))?.[1] ?? 0;
  if (size > most) wrong.push(`${name}: ${size.toFixed(0)} kB with all it loads, and ${most} kB are its budget`);
  heaviest.push({ name, size });
}

const search = [...files.keys()].filter((name) => name.startsWith("assets/search."));
if (search.length === 0) wrong.push("dist/ has no assets/search.*, which the search fetches");
for (const name of search) {
  const size = (await weight(name)) / 1000;
  if (size > INDEX_BUDGET) wrong.push(`${name}: ${size.toFixed(0)} kB, and ${INDEX_BUDGET} kB are its budget`);
}

for (const line of wrong) console.error(line);
asked(pages.size, "pages of the site");
asked(held, "links and files that they name");
const top = heaviest.sort((a, b) => b.size - a.size)[0];
console.log(`${pages.size} pages, ${wrong.length} wrong; the heaviest is ${top?.name} with ${top?.size.toFixed(0)} kB`);
process.exit(wrong.length > 0 ? 1 : 0);
