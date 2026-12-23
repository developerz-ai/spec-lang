// The page: it draws what the program says and hands it what somebody types. What a cell shows, what an edit does and
// what is refused are answers of the program, asked in sheet.ts.

import example from "./example.csv" with { type: "text" };
import { type Block, COLUMNS, type Line, lettersOf, nameOf, type Place, ROWS, Sheet } from "./sheet.ts";

const WIDTH = 104;
const HEIGHT = 24;
/** The column of row numbers. */
const MARGIN = 56;

function element<T extends Element>(id: string): T {
  const found = document.getElementById(id);
  if (found === null) throw new Error(`the page has no #${id}`);
  return found as unknown as T;
}

const scroll = element<HTMLElement>("scroll");
const body = element<HTMLElement>("body");
const columns = element<HTMLElement>("columns");
const rows = element<HTMLElement>("rows");
const cells = element<HTMLElement>("cells");
const arrows = element<SVGSVGElement>("arrows");
const drawn = element<SVGGElement>("drawn");
const entry = element<HTMLInputElement>("entry");
const editor = element<HTMLInputElement>("editor");
const status = element<HTMLElement>("status");
const file = element<HTMLInputElement>("file");

const sheet = new Sheet();
let here: Place = { row: 1, col: 1 };

const left = (col: number): number => MARGIN + (col - 1) * WIDTH;
const top = (row: number): number => (row - 1) * HEIGHT;
const between = (n: number, least: number, most: number): number => Math.min(Math.max(n, least), most);

function box(kind: string, text: string, style: Partial<CSSStyleDeclaration>): HTMLElement {
  const div = document.createElement("div");
  div.className = kind;
  div.textContent = text;
  Object.assign(div.style, style);
  return div;
}

/** Draws the part that is in view. */
function draw(): void {
  const firstRow = Math.floor(scroll.scrollTop / HEIGHT) + 1;
  const lastRow = Math.min(ROWS, firstRow + Math.ceil(scroll.clientHeight / HEIGHT));
  const firstColumn = Math.floor(scroll.scrollLeft / WIDTH) + 1;
  const lastColumn = Math.min(COLUMNS, firstColumn + Math.ceil(scroll.clientWidth / WIDTH));

  const heads: HTMLElement[] = [];
  for (let col = firstColumn; col <= lastColumn; col++) {
    const kind = col === here.col ? "head here" : "head";
    heads.push(box(kind, lettersOf(col), { left: `${left(col)}px`, width: `${WIDTH}px` }));
  }
  heads.push(box("head corner", "", { left: `${scroll.scrollLeft}px`, width: `${MARGIN}px` }));
  columns.replaceChildren(...heads);

  const numbers: HTMLElement[] = [];
  const shown: HTMLElement[] = [];
  for (let row = firstRow; row <= lastRow; row++) {
    const kind = row === here.row ? "head here" : "head";
    numbers.push(box(kind, String(row), { top: `${top(row)}px`, width: `${MARGIN}px` }));
    for (let col = firstColumn; col <= lastColumn; col++) {
      const at = { row, col };
      const isHere = row === here.row && col === here.col;
      const div = box(`cell ${sheet.kind(at)}${isHere ? " here" : ""}`, sheet.shown(at), {
        left: `${left(col)}px`,
        top: `${top(row)}px`,
      });
      div.dataset.row = String(row);
      div.dataset.col = String(col);
      shown.push(div);
    }
  }
  rows.replaceChildren(...numbers);
  cells.replaceChildren(...shown);
  drawArrows();
}

function svg(name: string, attributes: Record<string, number | string>): SVGElement {
  const made = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) made.setAttribute(key, String(value));
  return made;
}

type Point = { readonly x: number; readonly y: number };

/** The path from a point to the edge of the cell whose middle is `to`; null when the point is inside that cell. */
function lineInto(from: Point, to: Point): string | null {
  const x = to.x - from.x;
  const y = to.y - from.y;
  const inside = Math.min(WIDTH / 2 / Math.abs(x), HEIGHT / 2 / Math.abs(y));
  return inside >= 1 ? null : `M${from.x} ${from.y} ${to.x - x * inside} ${to.y - y * inside}`;
}

/** From each block the cell reads to the cell. */
function drawArrows(): void {
  Object.assign(arrows.style, {
    left: `${scroll.scrollLeft}px`,
    top: `${scroll.scrollTop}px`,
    width: `${scroll.clientWidth}px`,
    height: `${scroll.clientHeight}px`,
  });
  drawn.setAttribute("transform", `translate(${-scroll.scrollLeft} ${-scroll.scrollTop})`);
  const parts = sheet.readFrom(here).flatMap((b: Block) => {
    const area = svg("rect", {
      x: left(b.left),
      y: top(b.top),
      width: (b.right - b.left + 1) * WIDTH,
      height: (b.bottom - b.top + 1) * HEIGHT,
    });
    const line = lineInto(
      { x: left((b.left + b.right) / 2) + WIDTH / 2, y: top((b.top + b.bottom) / 2) + HEIGHT / 2 },
      { x: left(here.col) + WIDTH / 2, y: top(here.row) + HEIGHT / 2 },
    );
    return line === null ? [area] : [area, svg("path", { d: line, "marker-end": "url(#tip)" })];
  });
  drawn.replaceChildren(...parts);
}

function say(text: string, refused = false): void {
  status.textContent = text;
  status.classList.toggle("refused", refused);
}

/** The cell with its entry in the bar; an error in it is written out below, where there is room. */
function show(): void {
  element<HTMLOutputElement>("name").value = nameOf(here);
  entry.value = sheet.entry(here);
  say(sheet.kind(here) === "Bad" ? sheet.shown(here) : "");
  draw();
}

function go(to: Place): void {
  here = { row: between(to.row, 1, ROWS), col: between(to.col, 1, COLUMNS) };
  const x = left(here.col);
  const y = top(here.row);
  scroll.scrollLeft = between(scroll.scrollLeft, x + WIDTH - scroll.clientWidth, x - MARGIN);
  scroll.scrollTop = between(scroll.scrollTop, y + 2 * HEIGHT - scroll.clientHeight, y);
  show();
}

/** Shows the sheet after an edit, or why there was none. */
function did(refusal: string | null): void {
  show();
  if (refusal !== null) say(refusal, true);
}

function startTyping(text: string): void {
  entry.value = text;
  editor.value = text;
  editor.hidden = false;
  Object.assign(editor.style, { left: `${left(here.col)}px`, top: `${top(here.row)}px` });
  editor.focus();
}

function finishTyping(typed: string, step: Place): void {
  editor.hidden = true;
  scroll.focus();
  const refusal = sheet.put(here, typed);
  go({ row: here.row + step.row, col: here.col + step.col });
  if (refusal !== null) say(refusal, true);
}

function giveUp(): void {
  editor.hidden = true;
  scroll.focus();
  show();
}

/** What somebody was typing counts when they go elsewhere without a key. */
function leave(): void {
  if (entry.value === sheet.entry(here)) giveUp();
  else finishTyping(entry.value, { row: 0, col: 0 });
}

for (const input of [entry, editor]) {
  input.addEventListener("input", () => {
    (input === entry ? editor : entry).value = input.value;
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") finishTyping(input.value, { row: 1, col: 0 });
    else if (e.key === "Tab") finishTyping(input.value, { row: 0, col: 1 });
    else if (e.key === "Escape") giveUp();
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
}

const STEPS: Readonly<Record<string, Place>> = {
  ArrowUp: { row: -1, col: 0 },
  ArrowDown: { row: 1, col: 0 },
  ArrowLeft: { row: 0, col: -1 },
  ArrowRight: { row: 0, col: 1 },
  PageUp: { row: -20, col: 0 },
  PageDown: { row: 20, col: 0 },
  Enter: { row: 1, col: 0 },
  Tab: { row: 0, col: 1 },
};

scroll.addEventListener("keydown", (e) => {
  if (e.target !== scroll) return;
  const control = e.ctrlKey || e.metaKey;
  const step = STEPS[e.key];
  if (control && e.key.toLowerCase() === "z") did(e.shiftKey ? sheet.redo() : sheet.undo());
  else if (control && e.key.toLowerCase() === "y") did(sheet.redo());
  else if (control || e.altKey) return;
  else if (step !== undefined) go({ row: here.row + step.row, col: here.col + step.col });
  else if (e.key === "Delete" || e.key === "Backspace") did(sheet.put(here, ""));
  else if (e.key === "F2") startTyping(sheet.entry(here));
  else if ([...e.key].length === 1) startTyping(e.key);
  else return;
  e.preventDefault();
});

function placeOf(e: Event): Place | null {
  const target = (e.target as Element).closest<HTMLElement>(".cell");
  return target === null ? null : { row: Number(target.dataset.row), col: Number(target.dataset.col) };
}

cells.addEventListener("mousedown", (e) => {
  const place = placeOf(e);
  if (place === null) return;
  e.preventDefault();
  leave();
  go(place);
});
cells.addEventListener("dblclick", () => startTyping(sheet.entry(here)));

function onClick(id: string, act: () => void): void {
  element<HTMLButtonElement>(id).addEventListener("click", () => {
    leave();
    act();
  });
}

onClick("undo", () => did(sheet.undo()));
onClick("redo", () => did(sheet.redo()));
for (const line of ["row", "column"] as const satisfies readonly Line[]) {
  onClick(`insert-${line}`, () => did(sheet.insert(line, here)));
  onClick(`delete-${line}`, () => did(sheet.delete(line, here)));
}
onClick("open", () => file.click());
onClick("save-values", () => save(sheet.save(false)));
onClick("save-typed", () => save(sheet.save(true)));

file.addEventListener("change", async () => {
  const chosen = file.files?.[0];
  if (chosen !== undefined) did(sheet.open(await chosen.text()));
  file.value = "";
});

function save(text: string): void {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([text], { type: "text/csv" }));
  link.download = "sheet.csv";
  link.click();
  URL.revokeObjectURL(link.href);
}

columns.style.width = `${left(COLUMNS + 1)}px`;
Object.assign(body.style, { width: `${left(COLUMNS + 1)}px`, height: `${top(ROWS + 1)}px` });
scroll.addEventListener("scroll", draw);
new ResizeObserver(draw).observe(scroll);
did(sheet.open(example));
scroll.focus();
