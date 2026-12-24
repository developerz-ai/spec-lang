// The editor: a textarea the author types in, and a painted copy of its text on top that carries the colours, what the
// checks found, and where the counterexample is. The two are laid out by the same rules, so they line up.

import type { Edit } from "../engine/protocol.ts";
import { h } from "./dom.ts";
import { lines, type Token } from "./highlight.ts";

/** `ask`: nothing was found; the page asks the reader for an edit. */
export type Tone = "bad" | "warn" | "good" | "busy" | "blocked" | "ask";

/** A stretch of the text to underline, or to show as running or just edited. */
export type Mark = { from: number; to: number; tone: "bad" | "warn" | "now" | "edited" };

/** What a check found, at the end of the line `at` is in, with the fix one click away. */
export type Lens = { at: number; tone: Tone; text: string; fix?: { does: string; title: string; apply: () => void } };

/** The state of the check declared in the line `at` is in. */
export type Status = { at: number; tone: Tone; title: string };

export type Notes = { marks: Mark[]; lenses: Lens[]; statuses: Status[] };

const SIGN: Record<Tone, string> = { bad: "✗", warn: "!", good: "✓", busy: "…", blocked: "–", ask: "" };

export class Editor {
  readonly element: HTMLElement;
  readonly input: HTMLTextAreaElement;
  #gutter = h("div", { class: "gutter", "aria-hidden": true });
  #paint = h("div", { class: "paint", "aria-hidden": true });
  #notes: Notes = { marks: [], lenses: [], statuses: [] };
  /** The text as painted: what an edit changes. */
  #painted = "";

  constructor(typed: (text: string) => void) {
    this.input = h("textarea", {
      "aria-label": "The program",
      "aria-describedby": "editor-help",
      autocapitalize: "off",
      autocomplete: "off",
      spellcheck: "false",
      wrap: "off",
      input: () => {
        // What was found belongs to the text before this edit, and the next answer is some milliseconds away. The
        // signs beside the declarations stay, and move with them.
        const statuses = moved(this.#notes.statuses, this.#painted, this.text);
        this.#notes = { marks: [], lenses: [], statuses };
        this.#draw();
        typed(this.input.value);
      },
      keydown: (event) => this.#key(event as KeyboardEvent),
    });
    this.element = h(
      "div",
      { class: "editor" },
      h("div", { class: "sheet" }, this.#gutter, h("div", { class: "text" }, this.input, this.#paint)),
    );
  }

  get text(): string {
    return this.input.value;
  }

  /** Show another text. It cannot be undone into the one before. */
  open(text: string): void {
    this.input.value = text;
    this.#notes = { marks: [], lenses: [], statuses: [] };
    this.#draw();
  }

  annotate(notes: Notes): void {
    this.#notes = notes;
    this.#draw();
  }

  /** Make edits as if they were typed, so that the browser's undo takes them back. The focus stays where it is. */
  edit(edits: Edit[]): void {
    const focused = document.activeElement;
    for (const { place, text } of [...edits].sort((a, b) => b.place.from - a.place.from)) {
      this.input.focus({ preventScroll: true });
      this.input.setSelectionRange(place.from, place.to);
      const typed = text ? document.execCommand("insertText", false, text) : place.from === place.to || document.execCommand("delete");
      if (!typed) {
        this.input.setRangeText(text, place.from, place.to, "end");
        this.input.dispatchEvent(new Event("input"));
      }
    }
    if (focused !== this.input) {
      this.input.blur();
      if (focused instanceof HTMLElement) focused.focus({ preventScroll: true });
    }
  }

  /** Bring the line of an offset into view, without moving the page. */
  reveal(at: number): void {
    const line = this.#paint.children[lineOf(this.text, at)];
    if (!(line instanceof HTMLElement)) return;
    const [top, bottom] = [line.offsetTop, line.offsetTop + line.offsetHeight];
    const { scrollTop, clientHeight } = this.element;
    if (top < scrollTop || bottom > scrollTop + clientHeight) this.element.scrollTop = top - clientHeight / 3;
  }

  #key(event: KeyboardEvent): void {
    if (event.key !== "Tab" || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return;
    event.preventDefault();
    if (!document.execCommand("insertText", false, "  "))
      this.input.setRangeText("  ", this.input.selectionStart, this.input.selectionEnd, "end");
  }

  #draw(): void {
    const text = this.text;
    this.#painted = text;
    const rows = lines(text);
    const { marks, lenses, statuses } = this.#notes;
    const status = byLine(text, statuses);
    const lens = byLine(text, lenses);
    let at = 0;
    const painted = rows.map((row, i) => {
      const from = at;
      at += row.reduce((n, token) => n + token.text.length, 0) + 1;
      const now = marks.some((m) => m.tone === "now" && m.from < at && m.to > from);
      return h("div", { class: now ? "line now" : "line" }, ...paint(row, from, marks), ...(lens.get(i) ?? []).slice(0, 1).map(drawLens));
    });
    this.#paint.replaceChildren(...painted);
    const numbers = rows.map((_, i) => {
      const found = status.get(i)?.[0];
      if (!found) return h("div", {}, String(i + 1));
      return h("div", { class: `sign ${found.tone}`, title: found.title }, SIGN[found.tone]);
    });
    this.#gutter.replaceChildren(...numbers);
  }
}

/** Where the signs are after an edit: one after the first changed character moves by what the edit added. */
export function moved(statuses: Status[], before: string, after: string): Status[] {
  let same = 0;
  while (same < before.length && before[same] === after[same]) same++;
  return statuses.map((s) => (s.at < same ? s : { ...s, at: Math.max(same, s.at + after.length - before.length) }));
}

function lineOf(text: string, at: number): number {
  let line = 0;
  for (let i = text.indexOf("\n"); i !== -1 && i < at; i = text.indexOf("\n", i + 1)) line++;
  return line;
}

function byLine<T extends { at: number }>(text: string, items: T[]): Map<number, T[]> {
  return Map.groupBy(items, (item) => lineOf(text, item.at));
}

/** A line's tokens, cut where a mark starts or ends. */
function paint(row: Token[], from: number, marks: Mark[]): Node[] {
  const out: Node[] = [];
  let at = from;
  for (const token of row) {
    const end = at + token.text.length;
    const cuts = marks.flatMap((m) => [m.from, m.to]).filter((x) => x > at && x < end);
    const edges = [at, ...new Set(cuts.sort((a, b) => a - b)), end];
    for (const [i, start] of edges.slice(0, -1).entries()) {
      const stop = edges[i + 1] ?? end;
      const on = marks.filter((m) => m.tone !== "now" && m.from <= start && m.to >= stop).map((m) => `mark-${m.tone}`);
      const text = token.text.slice(start - at, stop - at);
      const classes = [token.kind === "plain" ? "" : `t-${token.kind}`, ...on].filter(Boolean).join(" ");
      out.push(classes ? h("span", { class: classes }, text) : document.createTextNode(text));
    }
    at = end;
  }
  return out;
}

function drawLens(lens: Lens): HTMLElement {
  const fix = lens.fix;
  return h(
    "span",
    { class: `lens ${lens.tone}` },
    lens.text && h("span", { class: "says" }, lens.text),
    fix && h("button", { type: "button", tabindex: -1, title: fix.title, click: fix.apply }, fix.does),
  );
}
