// The page: draws what the table shows and passes on what is clicked. Which moves there are, what they do and when it
// is over is the printed program's to say.

import { type Choice, Table, type View } from "./table.ts";
import type { Question } from "./thinker.ts";

/** The filled figure for both sides: the colour is the style's. The last sign asks for text, not for an emoji. */
const figures: Readonly<Record<string, string>> = { p: "♟", n: "♞", b: "♝", r: "♜", q: "♛", k: "♚" };
const names: Readonly<Record<string, string>> = {
  p: "pawn",
  n: "knight",
  b: "bishop",
  r: "rook",
  q: "queen",
  k: "king",
};
const files = [..."abcdefgh"];
const ranks = [..."87654321"];
/** What the rules refuse, as somebody at a board would put it. */
const refusals: Readonly<Record<string, string>> = {
  Illegal: "That is no legal move.",
  GameOver: "The game is over.",
  NothingToTakeBack: "There is no move to take back.",
  NothingToClaim: "There is no draw to claim yet.",
  NotAPosition: "That text is no position.",
  NotLawful: "No game can go on from that position.",
};

const byId = <T extends HTMLElement>(id: string): T => {
  const found = document.getElementById(id);
  if (!found) throw new Error(`the page has no #${id}`);
  return found as T;
};
const board = byId<HTMLDivElement>("board");
const officers = byId<HTMLDialogElement>("officers");
const form = byId<HTMLFormElement>("new");
const back = byId<HTMLButtonElement>("back");
const claim = byId<HTMLButtonElement>("claim");

const table = new Table();
let view = table.view();
let you: View["turn"] = "White";
let depth = 2n;
let held: string | null = null;
let thinker: Worker | null = null;

function element(tag: string, text: string, ...classes: string[]): HTMLElement {
  const made = document.createElement(tag);
  made.textContent = text;
  made.classList.add(...classes);
  return made;
}

function man(letter: string): HTMLElement {
  const kind = letter.toLowerCase();
  return element("span", `${figures[kind]}\uFE0E`, "man", letter === kind ? "black" : "white");
}

function square(name: string, dark: boolean, targets: ReadonlySet<string>): HTMLElement {
  const letter = view.men.get(name);
  const made = document.createElement("button");
  made.type = "button";
  made.className = `square ${dark ? "dark" : "light"}`;
  made.dataset.square = name;
  const kind = letter?.toLowerCase();
  const who = letter && kind ? `, ${letter === kind ? "black" : "white"} ${names[kind]}` : "";
  made.ariaLabel = `${name}${who}${targets.has(name) ? ", may move here" : ""}`;
  made.classList.toggle("held", name === held);
  made.classList.toggle("target", targets.has(name));
  made.classList.toggle("last", view.last.includes(name));
  if (letter) made.append(man(letter));
  return made;
}

function draw(): void {
  view = table.view();
  const turned = you === "Black";
  const targets = new Set(view.choices.filter((c) => c.from === held).map((c) => c.to));
  const rows = turned ? ranks.toReversed() : ranks;
  const columns = turned ? files.toReversed() : files;
  board.replaceChildren(
    ...rows.flatMap((rank, y) => columns.map((file, x) => square(`${file}${rank}`, (x + y) % 2 === 1, targets))),
  );
  byId("sentence").textContent = thinker ? `${view.sentence}, thinking` : view.sentence;
  const score = byId("score");
  score.replaceChildren(
    ...view.score.map((s, i) => {
      const item = element("li", s.said, s.side.toLowerCase());
      if (s.side === "White" || i === 0) item.dataset.number = `${s.number}${s.side === "White" ? "." : "..."}`;
      return item;
    }),
  );
  score.scrollTop = score.scrollHeight;
  back.disabled = view.score.length === 0;
  claim.disabled = !view.claimable || thinker !== null || view.turn !== you;
  (form.elements.namedItem("from") as HTMLInputElement).placeholder = view.text;
}

function say(refusal: string | null): void {
  byId("refused").textContent = refusal === null ? "" : (refusals[refusal] ?? refusal);
}

function stopThinking(): void {
  thinker?.terminate();
  thinker = null;
}

/** The other side's turn: asked on a thread of its own, played by the same rule as every move. */
function next(): void {
  held = null;
  stopThinking();
  if (!view.over && view.turn !== you) {
    thinker = new Worker("thinker.js", { type: "module" });
    thinker.onmessage = ({ data }: MessageEvent<string | null>) => {
      stopThinking();
      if (data !== null) say(table.play(data));
      draw();
    };
    thinker.onerror = (e) => {
      stopThinking();
      say(e.message);
      draw();
    };
    thinker.postMessage({ position: view.text, depth } satisfies Question);
  }
  draw();
}

function play(choice: Choice): void {
  say(table.play(choice.text));
  view = table.view();
  next();
}

/** One pair of squares can be four moves: a pawn that comes through becomes what the player picks. */
function pick(choices: readonly Choice[]): void {
  officers.replaceChildren(
    ...choices.map((c) => {
      const made = document.createElement("button");
      const letter = c.officer ?? "";
      made.type = "button";
      made.ariaLabel = names[letter] ?? letter;
      made.append(man(you === "White" ? letter.toUpperCase() : letter));
      made.onclick = () => {
        officers.close();
        play(c);
      };
      return made;
    }),
  );
  officers.showModal();
}

board.onclick = (e) => {
  const name = (e.target as HTMLElement).closest<HTMLElement>("[data-square]")?.dataset.square;
  if (!name || thinker || view.turn !== you) return;
  const chosen = view.choices.filter((c) => c.from === held && c.to === name);
  const only = chosen[0];
  if (chosen.length > 1) return pick(chosen);
  if (only) return play(only);
  held = name !== held && view.choices.some((c) => c.from === name) ? name : null;
  draw();
};

/** Back to the player's own last choice: the answer goes with it. */
back.onclick = () => {
  do say(table.back());
  while (table.view().score.length > 0 && table.view().turn !== you);
  view = table.view();
  next();
};

claim.onclick = () => {
  say(table.claim());
  draw();
};

form.onsubmit = (e) => {
  e.preventDefault();
  const given = new FormData(form);
  const from = `${given.get("from")}`.trim();
  const refused = table.start(from === "" ? undefined : from);
  say(refused);
  if (refused) return;
  you = given.get("side") === "Black" ? "Black" : "White";
  depth = BigInt(`${given.get("depth")}`);
  view = table.view();
  next();
};

draw();
