// Where things are. A page has the path its Markdown has in the repository, without the ending; a README.md is its
// folder. Links between pages are relative, so the site works under any path; only what must be absolute names SITE.

import { posix } from "node:path";

export const SITE = "https://developerz-ai.github.io/spec-lang/";
/** Where the site is on its server. Only the page of a missing address needs it, for it is shown under any address. */
export const ROOT_PATH = new URL(SITE).pathname;
export const REPOSITORY = "https://github.com/developerz-ai/spec-lang";

/** The folder of the messages: `codes.md` lists them, and each has a page as if it had a file there (errors.ts). */
export const MESSAGES = "src/crates/diag";

/** Files whose page is not where the rule puts it. */
const MOVED: Record<string, string> = {
  "README.md": "",
  // `play/` is the playground itself.
  "play/README.md": "play/README",
  [`${MESSAGES}/codes.md`]: "errors/",
};

/** Folders with a short address. */
const SHORT: [folder: string, address: string][] = [
  ["docs/learn/", "learn/"],
  [`${MESSAGES}/`, "errors/"],
];

/** The address of the page a file of the repository becomes, from the root of the site. */
export function addressOf(file: string): string {
  const moved = MOVED[file];
  if (moved !== undefined) return moved;
  const [folder = "", short = ""] = SHORT.find(([folder]) => file.startsWith(folder)) ?? [];
  const path = short + file.slice(folder.length);
  return path.endsWith("/README.md") ? path.slice(0, -"README.md".length) : path.replace(/\.(md|slg)$/, "");
}

/** Where the source of a page is, beside it: `docs/idea/01-language-card.md` for the page `docs/idea/01-language-card`. */
export const sourceOf = (address: string, ending: "md" | "slg" = "md"): string =>
  address === "" || address.endsWith("/") ? `${address}README.md` : `${address}.${ending}`;

/** The file a server answers an address with. */
export const fileOf = (address: string): string => (address === "" || address.endsWith("/") ? `${address}index.html` : `${address}.html`);

/** The link from one page to another, or to a file. */
export function link(from: string, to: string): string {
  const folder = from.slice(0, from.lastIndexOf("/") + 1);
  const path = posix.relative(`/${folder}`, `/${to}`);
  if (to !== "" && !to.endsWith("/")) return path;
  return path === "" ? "./" : `${path}/`;
}
