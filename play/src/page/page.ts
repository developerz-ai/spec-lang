// The page's one piece of state, and everything that moves between the program and the stage.

import type { Checker } from "../engine/checker.ts";
import type { Break, Edit, Replay, Source } from "../engine/protocol.ts";
import { annotate } from "./annotate.ts";
import { find, h } from "./dom.ts";
import { Editor } from "./editor.ts";
import { EXAMPLES, type Example } from "./examples.ts";
import { LESSONS } from "./lessons.ts";
import { begin, broken, type Results, type Verdict } from "./results.ts";
import { fromFragment, toFragment } from "./share.ts";
import { type Actions, type Broke, drawStage, onStage, type View } from "./stage.ts";
import { firstLook, moments } from "./trace.ts";

/** How long a text must stay unreadable before the stage says so, in milliseconds: half a word is not a mistake. */
const PATIENCE = 500;

export class Page {
  #checker: Checker | null = null;
  #files: Source[] = [];
  #active = 0;
  #example: Example | null = null;
  #view: View | null = null;
  /** The calls of the replay on the stage, to keep the reader's place while an equal one arrives. */
  #calls = "";
  /** When the text last changed; 0 while it is as it was opened. */
  #editedAt = 0;
  /** The page is making this edit, not the reader. */
  #making = false;
  #patience: ReturnType<typeof setTimeout> | undefined;
  /** The wrong edits of a program, how many were made, the one that is in, and the program before it. */
  #breaks: { list: Break[]; made: number; now: Broke | null; before: Source[] } | null = null;
  #editor = new Editor((text) => this.#typed(text));
  #stage = find("#stage");
  #actions: Actions = {
    moment: (index) => this.#moment(index),
    fix: (fix) => this.#edit(fix.edits),
    look: (verdict) => void this.#look(verdict),
    breakIt: () => void this.#breakIt(),
    putBack: () => this.#putBack(),
  };

  constructor() {
    find("#editor").replaceWith(this.#editor.element);
    const choose = (e: Example, title: string) =>
      h("button", { type: "button", "data-example": e.id, title, click: () => this.#show(e) }, e.name);
    find("#examples").replaceChildren(...EXAMPLES.map((e, i) => choose(e, `Key ${i + 1}`)));
    find("#lessons").append(...LESSONS.map((e) => choose(e, e.prompt)));
    find("#break").addEventListener("click", () => void this.#breakIt());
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
        this.#open(shared, "A program from a link. It runs here, in this page, and nowhere else.");
        return;
      }
    } catch (error) {
      this.#say(`This link cannot be read: ${error instanceof Error ? error.message : error}.`);
    }
    this.#show([...EXAMPLES, ...LESSONS].find((e) => `#${e.id}` === location.hash) ?? EXAMPLES[0]);
  }

  /** The interpreter is ready: check what is open. */
  run(checker: Checker): void {
    this.#checker = checker;
    this.#check();
  }

  fail(message: string): void {
    this.#stage.classList.remove("stale");
    this.#stage.replaceChildren(h("section", { class: "errors" }, h("h2", {}, "The interpreter stopped"), h("p", {}, message)));
  }

  // The program.

  #show(example: Example): void {
    this.#example = example;
    history.replaceState(null, "", `#${example.id}`);
    this.#open(example.files, example.prompt);
  }

  #open(files: Source[], prompt: string): void {
    this.#files = copy(files);
    this.#breaks = null;
    this.#view = null;
    this.#editedAt = 0;
    find("#prompt").textContent = prompt;
    for (const button of document.querySelectorAll<HTMLElement>("[data-example]")) {
      button.setAttribute("aria-pressed", String(button.dataset.example === this.#example?.id));
    }
    this.#editor.element.scrollTop = 0;
    this.#stage.scrollTop = 0;
    this.#showFile(0);
    this.#check();
  }

  #showFile(index: number): void {
    this.#active = index;
    this.#editor.open(this.#files[index]?.text ?? "");
    this.#annotate();
  }

  #typed(text: string): void {
    const file = this.#files[this.#active];
    if (!file) return;
    file.text = text;
    this.#editedAt = performance.now();
    // An edit of the reader's own makes the broken program theirs: there is nothing to put back.
    if (!this.#making) this.#breaks = null;
    this.#check();
  }

  /** Make edits that belong together: all are in one file. */
  #edit(edits: Edit[]): void {
    const file = this.#files.findIndex((f) => f.path === edits[0]?.place.file);
    if (file === -1) return;
    if (file !== this.#active) this.#showFile(file);
    this.#editor.edit(edits);
    this.#editor.reveal(edits[0]?.place.from ?? 0);
  }

  // The checks.

  #check(): void {
    if (!this.#checker) return;
    clearTimeout(this.#patience);
    this.#stage.classList.add("stale");
    const since = this.#editedAt;
    let results: Results | null = null;
    const known = (what: string) => {
      if (results) this.#known(results, since, what);
    };
    void this.#checker.check(copy(this.#files), {
      opened: (opened) => {
        results = begin(opened);
        known("opened");
      },
      judged: (index, ran, final) => {
        const verdict = results?.verdicts[index];
        if (!verdict) return;
        verdict.ran = ran;
        verdict.state = final ? "done" : "holding";
        known("judged");
      },
      finished: () => {
        if (!results) return;
        results.finished = true;
        known("finished");
      },
      stopped: (message) => this.fail(`It ran out of room on this program and was started again. ${message}`),
    });
  }

  /** More is known. The reader's place on the stage is kept where it still means the same. */
  #known(results: Results, since: number, what: string): void {
    const same = this.#view?.results === results ? this.#view : null;
    const bad = results.verdicts.some(broken);
    this.#view = {
      results,
      wanted: this.#view?.wanted ?? null,
      tour: same?.tour ?? null,
      moment: this.#view?.moment ?? 0,
      broke: this.#breaks?.now ?? null,
      found: same?.found ?? (bad && since > 0 ? performance.now() - since : null),
    };
    // Until it is known what to say, what was on the stage stays, greyed.
    const reads = results.opened.stage === "ready";
    const tried = results.finished || results.verdicts.every((v) => v.state !== "waiting");
    if (!reads && since > 0) this.#patience = setTimeout(() => this.#draw(), PATIENCE);
    else if (!reads || bad || tried || this.#stage.childElementCount === 0) this.#draw();
    // For whoever measures the page: from the edit to the first answer, and to a broken check on the stage.
    if (what === "opened" && since > 0) performance.measure("play:first-answer", { start: since });
    if (bad && since > 0 && !same?.found) performance.measure("play:first-broken", { start: since });
  }

  // The stage.

  #draw(): void {
    const view = this.#view;
    if (!view) return;
    this.#place(view);
    const focused = document.activeElement?.closest("#stage") ? document.activeElement : null;
    const inTrace = focused?.closest(".trace");
    this.#stage.classList.remove("stale");
    this.#stage.replaceChildren(...drawStage(view, this.#actions));
    if (inTrace) this.#stage.querySelector<HTMLElement>('.trace [aria-pressed="true"]')?.focus({ preventScroll: true });
    else if (focused) this.#stage.focus({ preventScroll: true });
    this.#hear();
    this.#annotate();
  }

  /** Start a replay at the moment that broke it, unless it is the one already on the stage. */
  #place(view: View): void {
    const replay: Replay | null = onStage(view)?.replay ?? null;
    const calls = JSON.stringify(replay?.steps.map((s) => [s.call, s.reply]) ?? null);
    if (replay && calls !== this.#calls) view.moment = view.tour ? Math.min(1, replay.steps.length) : firstLook(replay);
    this.#calls = calls;
  }

  /** The headline, for those who hear the page. */
  #hear(): void {
    const parts = [...this.#stage.querySelectorAll("h2, .verdict, .broken p:first-child")].map((e) => e.textContent);
    const heard = find("#heard");
    const text = parts.join(" ");
    if (heard.textContent !== text) heard.textContent = text;
  }

  #annotate(): void {
    const path = this.#files[this.#active]?.path;
    if (this.#view && path !== undefined) {
      const mend = (edits: Edit[]) => {
        this.#editor.input.focus({ preventScroll: true });
        this.#edit(edits);
      };
      this.#editor.annotate(annotate(this.#view, path, (fix) => mend(fix.edits)));
    }
    const bad = new Set((this.#view?.results.verdicts ?? []).filter(broken).map((v) => v.unit.place.file));
    for (const d of this.#view?.results.opened.diagnostics ?? []) if (d.severity === "error" && d.place) bad.add(d.place.file);
    const tab = (f: Source, i: number) =>
      h(
        "button",
        { type: "button", class: bad.has(f.path) ? "bad" : "", "aria-pressed": String(i === this.#active), click: () => this.#showFile(i) },
        f.path.replace(/^.*\//, "").replace(/\.slg$/, ""),
      );
    find("#files").replaceChildren(...(this.#files.length > 1 ? this.#files.map(tab) : []));
  }

  /** Choose a moment of the replay, and show its line. */
  #moment(index: number): void {
    if (!this.#view) return;
    this.#view.moment = index;
    this.#draw();
    const shown = onStage(this.#view);
    const place = shown?.replay ? moments(shown.replay)[index]?.place : null;
    if (!place) return;
    const file = this.#files.findIndex((f) => f.path === place.file);
    if (file === -1) return;
    if (file !== this.#active) this.#showFile(file);
    this.#editor.reveal(place.from);
  }

  /** Put a check on the stage: a broken one as it broke, a test that holds to step through. */
  async #look(verdict: Verdict): Promise<void> {
    const results = this.#view?.results;
    if (!results || !this.#checker) return;
    const replay = broken(verdict) ? null : await this.#checker.replay(verdict.index);
    // Other checks may have ended meanwhile, but the program must still be the same.
    const view = this.#view;
    if (view?.results !== results) return;
    if (replay) view.tour = { verdict, replay };
    else if (broken(verdict)) [view.tour, view.wanted] = [null, verdict.unit.decl];
    else return;
    this.#calls = "";
    this.#place(view);
    this.#moment(view.moment);
    this.#stage.scrollTop = 0;
    this.#stage.focus({ preventScroll: true });
    this.#stage.scrollIntoView({ block: "nearest" });
  }

  // Breaking it.

  async #breakIt(): Promise<void> {
    if (!this.#checker) return;
    if (this.#breaks) {
      this.#restore(this.#breaks.before);
    } else {
      if (this.#view?.results.verdicts.some(broken))
        return this.#say("It is broken already. Mend it, then see who notices the next break.");
      const before = copy(this.#files);
      const list = (await this.#checker.breaks()) ?? [];
      if (list.length === 0) return this.#say("There is nothing here to break: no rule and no function that loads.");
      const first = list.findIndex((b) => b.does === this.#example?.breakFirst);
      if (first > 0) list.unshift(...list.splice(first, 1));
      this.#breaks = { list, made: 0, now: null, before };
    }
    const breaks = this.#breaks;
    const next = breaks.list[breaks.made++ % breaks.list.length];
    const edit = next?.edits[0];
    if (!next || !edit) return;
    const { file, from, to } = edit.place;
    const was = breaks.before.find((f) => f.path === file)?.text.slice(from, to) ?? "";
    breaks.now = { does: next.does, was, place: { file, from, to: from + edit.text.length } };
    if (this.#view) this.#view = { ...this.#view, tour: null, wanted: null };
    this.#making = true;
    this.#edit(next.edits);
    this.#making = false;
  }

  #putBack(): void {
    if (!this.#breaks) return;
    this.#restore(this.#breaks.before);
    this.#breaks = null;
    this.#editedAt = 0;
    this.#check();
  }

  #restore(files: Source[]): void {
    this.#files = copy(files);
    const top = this.#editor.element.scrollTop;
    this.#showFile(this.#active);
    this.#editor.element.scrollTop = top;
  }

  // The rest.

  async #share(): Promise<void> {
    history.replaceState(null, "", await toFragment(this.#files));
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
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target === this.#editor.input) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      this.#stage.focus();
      return;
    }
    const act = this.#shortcut(event);
    if (!act) return;
    event.preventDefault();
    act();
  }

  #shortcut(event: KeyboardEvent): (() => void) | undefined {
    const example = /^[1-9]$/.test(event.key) ? EXAMPLES[Number(event.key) - 1] : undefined;
    if (example) return () => this.#show(example);
    const step = (by: number) => {
      const replay = this.#view && onStage(this.#view)?.replay;
      if (!this.#view || !replay) return undefined;
      const to = Math.min(moments(replay).length - 1, Math.max(0, this.#view.moment + by));
      return () => this.#moment(to);
    };
    // Up and down scroll the page, but in the list of calls they move along it.
    const inTrace = event.target instanceof Element && event.target.closest(".trace") !== null;
    switch (event.key) {
      case "ArrowLeft":
        return step(-1);
      case "ArrowRight":
        return step(1);
      case "ArrowUp":
        return inTrace ? step(-1) : undefined;
      case "ArrowDown":
        return inTrace ? step(1) : undefined;
      case "b":
        return () => void this.#breakIt();
      case "u":
        return () => this.#putBack();
      case "s":
        return () => void this.#share();
      case "e":
        return () => this.#editor.input.focus();
      default:
        return undefined;
    }
  }
}

function copy(files: Source[]): Source[] {
  return files.map((f) => ({ ...f }));
}
