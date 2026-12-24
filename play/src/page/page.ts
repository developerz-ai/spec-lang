// The playground around its board: which program is open, links, keys.

import type { Checker } from "../engine/checker.ts";
import { NEEDS, type Parts, startChecker } from "../engine/start.ts";
import { Board } from "./board.ts";
import { find, h } from "./dom.ts";
import { EXAMPLES, type Example } from "./examples.ts";
import { LESSONS } from "./lessons.ts";
import { fromFragment, toFragment } from "./share.ts";
import { startTheme } from "./theme.ts";

/** The playground in the page it is called from; `parts` says where its interpreter is. */
export async function openPlayground(parts: () => Parts | Promise<Parts>): Promise<void> {
  startTheme();
  const page = new Page();
  await page.arrive();
  try {
    page.run(await startChecker(await parts()));
  } catch (error) {
    page.fail(`${NEEDS} ${error}`);
  }
}

const ALL = [...EXAMPLES, ...LESSONS];

class Page {
  #example: Example | null = null;
  #board = new Board(
    { editor: find("#editor"), stage: find("#stage"), files: find("#files"), heard: find("#heard") },
    { say: (message) => this.#say(message) },
  );

  constructor() {
    const choose = (e: Example, title: string) =>
      h("button", { type: "button", "data-example": e.id, title, click: () => this.#show(e) }, e.name);
    find("#examples").replaceChildren(...EXAMPLES.map((e, i) => choose(e, `Key ${i + 1}`)));
    find("#lessons").append(...LESSONS.map((e) => choose(e, e.prompt)));
    find("#break").addEventListener("click", () => void this.#board.breakIt());
    find("#share").addEventListener("click", () => void this.#share());
    document.addEventListener("keydown", (event) => this.#key(event));
    addEventListener("hashchange", () => void this.arrive());
  }

  /** Open what the link says: a program it carries, an example it names, or the first example. */
  async arrive(): Promise<void> {
    try {
      const shared = await fromFragment(location.hash);
      if (shared) {
        this.#example = null;
        this.#open({ files: shared, prompt: "A program from a link. It runs here, in this page, and nowhere else." });
        return;
      }
    } catch (error) {
      this.#say(`This link cannot be read: ${error instanceof Error ? error.message : error}.`);
    }
    this.#show(ALL.find((e) => `#${e.id}` === location.hash) ?? EXAMPLES[0]);
  }

  /** The interpreter is ready: check what is open. */
  run(checker: Checker): void {
    this.#board.run(checker);
  }

  fail(message: string): void {
    this.#board.fail(message);
  }

  #show(example: Example): void {
    this.#example = example;
    history.replaceState(null, "", `#${example.id}`);
    this.#open(example);
  }

  #open(program: Pick<Example, "files" | "prompt" | "breakFirst">): void {
    find("#prompt").textContent = program.prompt;
    for (const button of document.querySelectorAll<HTMLElement>("[data-example]")) {
      button.setAttribute("aria-pressed", String(button.dataset.example === this.#example?.id));
    }
    this.#board.open(program);
  }

  async #share(): Promise<void> {
    history.replaceState(null, "", await toFragment(this.#board.files));
    try {
      await navigator.clipboard.writeText(location.href);
      this.#say("Link copied. The program is in the link itself.");
    } catch {
      this.#say("The program is in the address of this page: copy it from there.");
    }
  }

  #say(message: string): void {
    const said = find("#said");
    said.textContent = message;
    said.classList.remove("shown");
    void said.offsetWidth;
    said.classList.add("shown");
  }

  #key(event: KeyboardEvent): void {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target === this.#board.editor.input) return;
    const act = this.#shortcut(event.key);
    if (!act) return;
    event.preventDefault();
    act();
  }

  #shortcut(key: string): (() => void) | undefined {
    const example = /^[1-9]$/.test(key) ? EXAMPLES[Number(key) - 1] : undefined;
    if (example) return () => this.#show(example);
    switch (key) {
      case "ArrowLeft":
        return () => this.#board.step(-1);
      case "ArrowRight":
        return () => this.#board.step(1);
      case "b":
        return () => void this.#board.breakIt();
      case "u":
        return () => this.#board.putBack();
      case "s":
        return () => void this.#share();
      case "e":
        return () => this.#board.editor.input.focus();
      default:
        return undefined;
    }
  }
}
