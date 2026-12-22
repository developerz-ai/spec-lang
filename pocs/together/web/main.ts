// The page: it passes on what the two boxes hold and draws what together.page says. No line here knows what an edit is.
import { type Handlers, World } from "../gen/bun/src/machine.ts";
import { Failure } from "../gen/bun/src/runtime/index.ts";
import * as page from "../gen/bun/src/together/page.ts";

/** The program can also run in a shell, where it prints. Nothing the page calls does. */
const silent: Handlers["out"] = { line: () => null, text: () => "", save: () => null, restore: () => undefined };
const world = new World({ out: silent });

/** What a refusal is called where a person reads it. */
const WORDS: Record<string, string> = { NothingToUndo: "Nothing to undo", NothingToRedo: "Nothing to redo", NothingToDo: "" };

/** A place in a text: the program counts characters, a box counts UTF-16 units. */
const characters = (text: string, units: number): bigint => BigInt([...text.slice(0, units)].length);
const units = (text: string, characters: bigint): number => [...text].slice(0, Number(characters)).join("").length;

function find<T extends Element>(root: ParentNode, selector: string, type: new () => T): T {
  const found = root.querySelector(selector);
  if (!(found instanceof type)) throw new Error(`the page has no ${selector}`);
  return found;
}

const flip = find(document, "#flip", HTMLButtonElement);
const desks = [1n, 2n].map((side) => {
  const root = find(document, `[data-side="${side}"]`, HTMLElement);
  return {
    side,
    root,
    box: find(root, "textarea", HTMLTextAreaElement),
    says: find(root, "[role=status]", HTMLElement),
    pieces: find(root, ".pieces", HTMLElement),
    held: find(root, ".held", HTMLElement),
  };
});
type Desk = (typeof desks)[number];

function element(tag: string, text: string): HTMLElement {
  const made = document.createElement(tag);
  made.textContent = text;
  return made;
}

function draw(): void {
  const apart = page.isApart(world);
  document.body.toggleAttribute("data-apart", apart);
  flip.setAttribute("aria-checked", String(!apart));
  flip.textContent = apart ? "Join the wire" : "Cut the wire";
  for (const { side, root, box, pieces, held } of desks) {
    const text = page.text(world, side);
    if (box.value !== text) box.value = text;
    const caret = units(text, page.caretAt(world, side));
    if (box.selectionStart === box.selectionEnd && box.selectionStart !== caret) box.setSelectionRange(caret, caret);
    pieces.replaceChildren(
      ...page.pieces(world, side).map((p) => {
        const made = element(p.gone ? "del" : "span", p.text);
        made.dataset.by = String(p.by);
        return made;
      }),
    );
    const waiting = page.heldBack(world, side);
    root.toggleAttribute("data-waits", waiting.length > 0);
    held.replaceChildren(...waiting.map((line) => element("li", line)));
  }
}

/** Does it and draws what came of it; a refusal is said at the desk it was asked at. */
function tell(desk: Desk | undefined, act: () => unknown): void {
  for (const d of desks) d.says.textContent = "";
  try {
    act();
  } catch (e) {
    if (!(e instanceof Failure) || !desk) throw e;
    desk.says.textContent = WORDS[e.failure] ?? e.failure;
  }
  draw();
}

const undo = (d: Desk) => tell(d, () => page.undo(world, d.side));
const redo = (d: Desk) => tell(d, () => page.redo(world, d.side));

for (const desk of desks) {
  const { side, root, box } = desk;
  const typed = () => tell(desk, () => page.typed(world, side, box.value, characters(box.value, box.selectionEnd)));
  // While a letter is being put together (an accent, a word in Pinyin), the box holds a draft.
  box.addEventListener("input", (e) => {
    if (!(e instanceof InputEvent && e.isComposing)) typed();
  });
  box.addEventListener("compositionend", typed);
  box.addEventListener("selectionchange", () => {
    if (box.value === page.text(world, side)) page.pointed(world, side, characters(box.value, box.selectionEnd));
  });
  box.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const key = e.key.toLowerCase();
    if (key !== "z" && key !== "y") return;
    e.preventDefault();
    if (key === "y" || e.shiftKey) redo(desk);
    else undo(desk);
  });
  find(root, "[data-do=undo]", HTMLButtonElement).addEventListener("click", () => undo(desk));
  find(root, "[data-do=redo]", HTMLButtonElement).addEventListener("click", () => redo(desk));
}
flip.addEventListener("click", () => tell(undefined, () => page.flip(world)));

draw();
