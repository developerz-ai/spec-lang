// What every page has: the head, the bar on top, the foot.

import { link, REPOSITORY, ROOT_PATH, SITE } from "./address.ts";
import type { Assets } from "./assets.ts";
import { toHtml } from "./html.ts";

/** What the pages hold of others, with the notices that go with it. */
export const LICENSES = "LICENSES.txt";

export type Page = {
  /** From the root of the site: `docs/idea/`, `errors/E-OPEN`. */
  address: string;
  title: string;
  description: string;
  body: string;
  /** Style sheets and scripts beside those of every page. */
  styles?: string[];
  scripts?: string[];
  /** The source of the page for whoever reads text, as an address of this site. */
  source?: { address: string; type: "text/markdown" | "text/plain" };
  /** The page of a missing address is shown under any address. */
  anywhere?: boolean;
};

/** What a link to the site looks like elsewhere, 1280 by 640. */
export const PICTURE = "docs/assets/social.png";

const NAV: [name: string, address: string][] = [
  ["Learn", "learn/"],
  ["Playground", "play/"],
  ["Docs", "docs/"],
  ["Messages", "errors/"],
];

/** How a page writes the address of another one, or of a file. */
export const linksFrom =
  ({ address, anywhere }: Pick<Page, "address" | "anywhere">) =>
  (to: string): string =>
    anywhere ? ROOT_PATH + to : link(address, to);

/** Runs before the first paint: the colours the reader chose, and that there are scripts at all. */
const FIRST = `document.documentElement.classList.add("js");try{document.documentElement.dataset.theme=localStorage.getItem("theme")??""}catch{}`;

const digest = new Bun.CryptoHasher("sha256").update(FIRST).digest("base64");

/** Nothing comes from another server, and the browser holds the page to it. */
const POLICY = [
  "default-src 'none'",
  `script-src 'self' 'wasm-unsafe-eval' 'sha256-${digest}'`,
  "style-src 'self'",
  "font-src 'self'",
  "img-src 'self' data:",
  "connect-src 'self'",
  "worker-src 'self'",
  "base-uri 'self'",
  "form-action 'none'",
].join("; ");

/** The head that every page shares, the playground too. */
export function head(page: Omit<Page, "body">, assets: Assets): string {
  const { address, title, description, styles = [], scripts = [], source, anywhere } = page;
  const to = linksFrom(page);
  const full = address === "" ? title : `${title} · spec-lang`;
  const canonical = SITE + address;
  return [
    '<meta charset="utf-8">',
    `<meta http-equiv="Content-Security-Policy" content="${POLICY}">`,
    '<meta name="viewport" content="width=device-width, initial-scale=1">',
    '<meta name="color-scheme" content="light dark">',
    anywhere ? '<meta name="robots" content="noindex">' : `<link rel="canonical" href="${canonical}">`,
    `<title>${toHtml(full)}</title>`,
    `<meta name="description" content="${toHtml(description)}">`,
    `<meta property="og:site_name" content="spec-lang">`,
    `<meta property="og:type" content="website">`,
    `<meta property="og:title" content="${toHtml(title)}">`,
    `<meta property="og:description" content="${toHtml(description)}">`,
    `<meta property="og:url" content="${canonical}">`,
    `<meta property="og:image" content="${SITE}${PICTURE}">`,
    '<meta property="og:image:width" content="1280">',
    '<meta property="og:image:height" content="640">',
    '<meta property="og:image:alt" content="Three tests of a transfer pass; its law is false after two calls">',
    '<meta name="twitter:card" content="summary_large_image">',
    `<link rel="icon" type="image/svg+xml" href="${to("favicon.svg")}">`,
    ...(source ? [`<link rel="alternate" type="${source.type}" href="${to(source.address)}">`] : []),
    ...assets.early.map((font) => `<link rel="preload" as="font" type="font/woff2" crossorigin href="${to(font)}">`),
    `<script>${FIRST}</script>`,
    ...styles.map((s) => `<link rel="stylesheet" href="${to(s)}">`),
    ...scripts.map((s) => `<script type="module" src="${to(s)}"></script>`),
  ].join("\n");
}

export function layout(page: Page, assets: Assets, version: string): string {
  const { address, body, styles = [], scripts = [] } = page;
  const to = linksFrom(page);
  const nav = NAV.map(([name, target]) => {
    const here =
      target === "docs/" ? !NAV.some(([, t]) => t !== target && address.startsWith(t)) && address !== "" : address.startsWith(target);
    return `<a href="${to(target)}"${here && !page.anywhere ? ' aria-current="true"' : ""}>${name}</a>`;
  });
  return `<!doctype html>
<html lang="en">
<head>
${head({ ...page, styles: [assets.site.css, ...styles], scripts: [assets.site.js, ...scripts] }, assets)}
</head>
<body>
<a class="skip" href="#content">To the content</a>
<header class="bar">
<a class="name" href="${to("")}">spec-lang</a>
<nav aria-label="Site">${nav.join("")}<a href="${REPOSITORY}">GitHub</a></nav>
<div class="find" role="search">
<input id="find" type="search" placeholder="Search" aria-label="Search the site" autocomplete="off" role="combobox" aria-expanded="false" aria-controls="found" data-index="${to(assets.search)}" data-root="${to("")}">
<kbd>/</kbd>
<ol id="found" role="listbox" aria-label="Found" hidden></ol>
</div>
<button type="button" id="theme"></button>
</header>
${body}
<footer class="foot">
<p>spec-lang ${toHtml(version)} · <a href="${REPOSITORY}/blob/main/LICENSE">MIT</a> · <a href="${REPOSITORY}">source</a>${
    page.source ? ` · <a href="${to(page.source.address)}">this page as text</a>` : ""
  } · <a href="${to(LICENSES)}">licences of what is in it</a> · <a href="${to("llms.txt")}">llms.txt</a></p>
<p>Maintained by <a href="https://www.developerz.ai">developerz.ai</a> · more on <a href="https://sebyx07.com/projects/spec-lang">sebyx07.com</a></p>
<p>This site asks no other server for anything and sets no cookies.</p>
</footer>
</body>
</html>
`;
}
