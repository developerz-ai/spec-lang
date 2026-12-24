// The search box: the index is fetched when somebody first turns to it. Arrows choose, Enter opens, Escape leaves.

import { find, h } from "../../play/src/page/dom.ts";
import { type Entry, type Found, search } from "./index.ts";

export function startSearch(): void {
  const input = find<HTMLInputElement>("#find");
  const list = find("#found");
  const { index = "", root = "" } = input.dataset;
  let entries: Promise<Entry[]> | null = null;
  let chosen = -1;

  const load = () => {
    entries ??= fetch(index).then((answer) => {
      if (!answer.ok) throw new Error(`the index of the search answered ${answer.status}`);
      return answer.json() as Promise<Entry[]>;
    });
    return entries;
  };
  const choose = (to: number) => {
    const rows = [...list.children];
    chosen = rows.length === 0 ? -1 : (to + rows.length) % rows.length;
    for (const [i, row] of rows.entries()) row.setAttribute("aria-selected", String(i === chosen));
    rows[chosen]?.scrollIntoView({ block: "nearest" });
    if (chosen === -1) input.removeAttribute("aria-activedescendant");
    else input.setAttribute("aria-activedescendant", `found-${chosen}`);
  };
  const show = (rows: Node[]) => {
    list.replaceChildren(...rows);
    list.hidden = rows.length === 0;
    input.setAttribute("aria-expanded", String(rows.length > 0));
  };
  const close = () => show([]);

  const draw = async () => {
    const query = input.value;
    try {
      const all = await load();
      if (input.value !== query) return;
      const found = search(all, query);
      if (found.length === 0 && query.trim() !== "") show([h("li", { class: "none" }, `Nothing has all of “${query.trim()}”.`)]);
      else show(found.map((f, i) => row(f, i, root)));
      choose(0);
    } catch (error) {
      entries = null;
      show([h("li", { class: "none" }, `The search does not answer: ${error instanceof Error ? error.message : error}.`)]);
    }
  };

  input.addEventListener("focus", () => void load().catch(() => {}));
  input.addEventListener("input", () => void draw());
  input.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") choose(chosen + 1);
    else if (event.key === "ArrowUp") choose(chosen - 1);
    else if (event.key === "Enter") list.children[chosen]?.querySelector("a")?.click();
    else if (event.key === "Escape") {
      close();
      input.blur();
    } else return;
    event.preventDefault();
  });
  // Leaving the box closes the list, but not before a click in it has been taken.
  input.parentElement?.addEventListener("focusout", (event) => {
    if (!(event.relatedTarget instanceof Node && input.parentElement?.contains(event.relatedTarget))) close();
  });
  list.addEventListener("mousedown", (event) => event.preventDefault());
  document.addEventListener("keydown", (event) => {
    if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target instanceof Element && event.target.closest("input, textarea")) return;
    event.preventDefault();
    input.focus();
  });
}

function row(found: Found, i: number, root: string): HTMLElement {
  return h(
    "li",
    { role: "option", id: `found-${i}`, "aria-selected": "false" },
    h(
      "a",
      { href: root + found.address, tabindex: -1 },
      h("b", {}, ...marked(found.page, found.words)),
      found.heading && h("span", { class: "heading" }, ...marked(found.heading, found.words)),
      h("span", { class: "around" }, ...marked(found.around, found.words)),
    ),
  );
}

/** A text with the words in it marked. */
function marked(text: string, words: string[]): (Node | string)[] {
  const any = new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "gi");
  return text.split(any).map((part, i) => (i % 2 === 1 ? h("mark", {}, part) : part));
}
