// The page: shows the moves of a history that page.ts of scripts/ computed. It draws what it is given.
import type { Frame, MessageView, ServerView } from "../lib/replay.ts";

export type History = { name: string; about: string; known: string; laws: { name: string; text: string }[]; frames: Frame[] };

const at = <T extends HTMLElement>(id: string): T => {
  const found = document.getElementById(id);
  if (!found) throw new Error(`the page has no #${id}`);
  return found as T;
};
const make = (tag: string, text = "", name = ""): HTMLElement => {
  const node = document.createElement(tag);
  node.textContent = text;
  if (name) node.className = name;
  return node;
};
const inTerm = (term: number, node: HTMLElement): HTMLElement => {
  node.style.setProperty("--term", String(term));
  return node;
};

const histories: History[] = JSON.parse(at("histories").textContent ?? "[]");
const slider = at<HTMLInputElement>("at");
let step = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let history = histories[0] as History;

function row(s: ServerView, was: ServerView | undefined): HTMLElement {
  const tr = make("tr", "", JSON.stringify(s) === JSON.stringify(was ?? s) ? "" : "changed");
  const log = make("td");
  s.log.forEach((entry, i) => {
    const box = inTerm(entry.term, make("span", "", i < s.committed ? "entry committed" : "entry"));
    box.append(make("small", String(entry.term)), make("span", entry.text));
    log.append(box);
  });
  const term = make("td");
  term.append(inTerm(s.term, make("span", String(s.term), "term")));
  tr.append(
    make("td", `S${s.no}`),
    make("td", s.role.toLowerCase(), s.role.toLowerCase()),
    term,
    make("td", s.vote === null ? "nobody" : `S${s.vote}`),
    log,
  );
  return tr;
}

function message(m: MessageView, taken: boolean): HTMLElement {
  const li = make("li", "", taken ? "taken" : "");
  li.append(make("b", `S${m.from} → S${m.to}`), inTerm(m.term, make("span", `term ${m.term}`, "term")), m.says);
  return li;
}

function draw(): void {
  const frame = history.frames[step] as Frame;
  const last = history.frames.length - 1;
  at("about").textContent = history.about.replace(/^./, (c) => c.toUpperCase());
  at("known").textContent = history.known;
  at("what").textContent = frame.what;
  at("count").textContent = `${step} of ${last}`;
  slider.max = String(last);
  slider.value = String(step);
  at<HTMLButtonElement>("back").disabled = step === 0;
  at<HTMLButtonElement>("next").disabled = step === last;
  at("play").textContent = timer === undefined ? "Play" : "Stop";
  const was = history.frames[step - 1]?.world.servers;
  at("servers").replaceChildren(...frame.world.servers.map((s, i) => row(s, was?.[i])));
  const next = history.frames[step + 1]?.took ?? null;
  at("under").textContent = `Under way: ${frame.world.net.length || "nothing"}`;
  at("net").replaceChildren(...frame.world.net.map((m, i) => message(m, i === next)));
  const law = at("law");
  law.hidden = frame.broken.length === 0;
  law.replaceChildren(
    ...frame.broken.flatMap((name) => [make("strong", `Broken: ${name}`), make("p", history.laws.find((l) => l.name === name)?.text)]),
  );
  for (const a of at("mistakes").querySelectorAll("a")) {
    if (a.hash.split("/")[0] === `#${history.name}`) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
  window.history.replaceState(null, "", `#${history.name}/${step}`);
}

function stop(): void {
  clearInterval(timer);
  timer = undefined;
}

function go(to: number): void {
  step = Math.min(Math.max(to, 0), history.frames.length - 1);
  if (step === history.frames.length - 1) stop();
  draw();
}

/** `#figure_8/12`: a history and how far. */
function open(): void {
  const [name, to = "0"] = location.hash.slice(1).split("/");
  history = histories.find((h) => h.name === name) ?? (histories[0] as History);
  stop();
  go(Number(to) || 0);
}

at("mistakes").append(
  ...histories.map((h) => {
    const li = make("li");
    const a = make("a", h.name.replaceAll("_", " ")) as HTMLAnchorElement;
    a.href = `#${h.name}/0`;
    li.append(a);
    return li;
  }),
);
at("back").onclick = () => go(step - 1);
at("next").onclick = () => go(step + 1);
at("play").onclick = () => {
  if (timer !== undefined) stop();
  else {
    if (step === history.frames.length - 1) step = 0;
    timer = setInterval(() => go(step + 1), 1200);
  }
  draw();
};
slider.oninput = () => go(Number(slider.value));
window.onhashchange = open;
window.onkeydown = (e) => {
  if (e.target === slider) return;
  if (e.key === "ArrowLeft") go(step - 1);
  if (e.key === "ArrowRight") go(step + 1);
};
open();
