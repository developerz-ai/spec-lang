// Writes the site: `bun scripts/build.ts <spec_lang_play.wasm>` fills dist/. Everything in it comes from the repository;
// SITE_RELEASE names the newest published release when there is one, which nothing in the repository can say.

import { mkdir, rm } from "node:fs/promises";
import { dirname, join } from "node:path";
import { licenses } from "../../play/scripts/licenses.ts";
import { toFragment } from "../../play/src/page/share.ts";
import { fences, program } from "../../scripts/docs/fences.ts";
import { ROOT } from "../../scripts/lib/files.ts";
import { links } from "../../scripts/lib/markdown.ts";
import { addressOf, fileOf, SITE, sourceOf } from "./address.ts";
import { assets, type Files } from "./assets.ts";
import { read } from "./book.ts";
import { document } from "./docs.ts";
import { found, front, SENTENCE, TITLE } from "./front.ts";
import { Judge, verdictOf } from "./judge.ts";
import { head, LICENSES, layout, linksFrom, type Page, PICTURE } from "./layout.ts";
import { lessonPage, lessons } from "./lessons.ts";
import { index, LESSONS, library } from "./library.ts";
import { type Around, type Known, keyOf, type Rendered, render, withoutMarks } from "./markdown.ts";

const DIST = join(import.meta.dir, "../dist");

const [wasm] = Bun.argv.slice(2);
if (!wasm) throw new Error("usage: bun scripts/build.ts <spec_lang_play.wasm>");
const release = process.env.SITE_RELEASE ?? "";
const version = /^version = "(.+)"$/m.exec(await read("src/Cargo.toml"))?.[1];
if (!version) throw new Error("src/Cargo.toml has no version");

const judge = await Judge.start(await Bun.file(wasm).bytes());
const { texts, documents, messages } = await library(judge);
const taught = await lessons();
const around: Around = {
  pages: new Set([...texts.keys(), ...taught.map((l) => l.file), "README.md"]),
  programs: await programs([...texts.values()]),
};
const rendered = new Map([...texts].map(([file, text]): [string, Rendered] => [file, render(file, text, around)]));
const titles = new Map([...rendered].map(([file, page]) => [file, page.title]));

const files: Files = new Map();
const used = await assets(wasm, JSON.stringify([found(version, release), ...index(rendered, taught)]), files);
const put = (page: Page) => files.set(fileOf(page.address), layout(page, used, version));
const inRepository = (file: string) => Bun.file(join(ROOT, file)).bytes();

put({
  address: "",
  title: TITLE,
  description: SENTENCE,
  body: await front(judge, version, release),
  styles: [used.front.css],
  scripts: [used.front.js],
  source: { address: "llms.txt", type: "text/plain" },
});
for (const [file, page] of rendered) {
  const address = addressOf(file);
  const source = sourceOf(address);
  const group = messages.some((g) => g.files.includes(file)) ? messages : documents;
  const body =
    file === LESSONS
      ? `<main id="content" class="prose alone"><article>\n${page.html}</article></main>`
      : document(file, page, group, titles);
  files.set(source, texts.get(file) ?? "");
  put({ address, title: page.title, description: page.description, body, source: { address: source, type: "text/markdown" } });
  for (const image of page.images) files.set(image, await inRepository(image));
}
for (const lesson of taught) {
  files.set(sourceOf(addressOf(lesson.file), "slg"), lesson.text);
  put(await lessonPage(lesson, taught, judge, around, used));
}
files.set("play/index.html", playground(await read("play/src/page/index.html")));
files.set("404.html", layout(missing(), used, version));
files.set("favicon.svg", await inRepository("site/src/favicon.svg"));
for (const file of ["llms.txt", PICTURE]) files.set(file, await inRepository(file));
files.set(LICENSES, await licenses());
// What an agent is told to read is there under the path it is told, also what is no page here or has a shorter address.
for (const { target } of links(await read("llms.txt"))) {
  if (!/^[a-z]+:/i.test(target) && !files.has(target)) files.set(target, await inRepository(target));
}
const addresses = [...files.keys()]
  .filter((f) => f.endsWith(".html") && f !== "404.html")
  .map((f) => f.replace(/index\.html$|\.html$/, ""));
files.set("sitemap.xml", sitemap(addresses.sort()));

await rm(DIST, { recursive: true, force: true });
for (const [file, content] of files) {
  await mkdir(dirname(join(DIST, file)), { recursive: true });
  await Bun.write(join(DIST, file), content);
}
console.log(`site/dist: ${addresses.length} pages, ${files.size} files, version ${version}${release ? `, release ${release}` : ""}`);

/** The program behind every `slg` fence, whole with what the comment above it holds: what the interpreter says of it, and
 * its link into the playground. That one takes no library of its own, so a fence that is one has neither, as has one that
 * lacks more than its comment says. */
async function programs(markdown: string[]): Promise<Around["programs"]> {
  const out = new Map<string, Known>();
  for (const fence of markdown.flatMap((text) => fences(text))) {
    const source = withoutMarks(fence.source).trim();
    const files = [...program({ ...fence, source })].map(([path, text]) => ({ path, text }));
    const key = keyOf(source, fence.around);
    if (out.has(key) || files.some((f) => f.path.startsWith("../"))) continue;
    const verdict = verdictOf(await judge.judge(files), fence.shows);
    if (verdict.is !== "part") out.set(key, { verdict, isCut: fence.around !== "", fragment: await toFragment(files) });
  }
  return out;
}

/** The page of play/, its parts beside it and its links within the site. */
function playground(template: string): string {
  const own = {
    address: "play/",
    title: "Playground",
    description:
      "Write rules, and laws they must keep. Every edit is attacked with random calls; a broken law shows the shortest way to break it.",
    styles: [used.play.css],
    scripts: [used.play.js],
  };
  return template
    .replace(/<head>[\s\S]*<\/head>/, () => `<head>\n${head(own, used)}\n</head>`)
    .replace(/<script type="text\/plain"[\s\S]*<\/script>\n/, "")
    .replace('href="LICENSES.txt"', `href="../${LICENSES}"`)
    .replaceAll(`href="${SITE}`, 'href="../');
}

function missing(): Page {
  const page = { address: "404", anywhere: true };
  const to = linksFrom(page);
  const body = `<main id="content" class="prose alone"><article><h1>Nothing here</h1>
<p>No page has this address. The search on top knows them all; or start at the <a href="${to("")}">front page</a>, the <a href="${to("learn/")}">lessons</a> or the <a href="${to("docs/")}">docs</a>.</p></article></main>`;
  return { ...page, title: "Nothing here", description: "No page has this address.", body };
}

function sitemap(addresses: string[]): string {
  const urls = addresses.map((a) => `<url><loc>${SITE}${a}</loc></url>`).join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls}\n</urlset>\n`;
}
