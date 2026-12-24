// A program and what its checks found: the editor, the stage, and everything that moves between the two. The playground
// is one board with a page around it; the site puts one in its front page and in every lesson.

import type { Checker } from "../engine/checker.ts";
import type { Break, Edit, Replay, Source } from "../engine/protocol.ts";
import { annotate } from "./annotate.ts";
import { h } from "./dom.ts";
import { Editor } from "./editor.ts";
import { begin, broken, type Results, type Verdict } from "./results.ts";
import { type Actions, type Broke, drawStage, type Invite, onStage, type View } from "./stage.ts";
import { firstLook, moments } from "./trace.ts";

/** How long a text must stay unreadable before the stage says so, in milliseconds: half a word is not a mistake. */
const PATIENCE = 500;

/** The elements a board fills. */
export type Places = {
  editor: HTMLElement;
  stage: HTMLElement;
  /** A tab for each file, when there are several. */
  files: HTMLElement;
  /** Says the headline of the stage to those who hear the page. */
  heard: HTMLElement;
};

/** The answer to one edit: what it was, and the milliseconds from the edit until it was on the page. */
export type Answer = { found: "unread" | "broken" | "held"; ms: number; results: Results };

export type Listener = {
  say(message: string): void;
  /** Once for each edit that got an answer before the next one. */
  answered?(answer: Answer): void;
};

export type Program = {
  files: Source[];
  /** The wrong edit that makes its point best. */
  breakFirst?: string;
  /** What the button of that edit says, in place of "Break it for me", and the text of the first file it stands at. */
  invite?: { does: string; text: string };
};

export class Board {
  readonly editor = new Editor((text) => this.#typed(text));
  #places: Places;
  #listener: Listener;
  /** Once it is there: what the reader asks for before is answered then. */
  #ready = Promise.withResolvers<Checker>();
  #checker: Checker | null = null;
  #program: Program = { files: [] };
  #files: Source[] = [];
  #active = 0;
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
  #actions: Actions = {
    moment: (index) => this.#moment(index),
    fix: (fix) => this.#edit(fix.edits),
    look: (verdict) => void this.#look(verdict),
    breakIt: () => void this.breakIt(),
    putBack: () => this.putBack(),
  };

  constructor(places: Places, listener: Listener) {
    this.#places = places;
    this.#listener = listener;
    places.editor.replaceChildren(this.editor.element);
    this.editor.input.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      places.stage.focus();
    });
    places.stage.addEventListener("keydown", (event) => this.#key(event));
  }

  /** The interpreter is ready: check what is open. */
  run(checker: Checker): void {
    this.#checker = checker;
    this.#check();
    this.#ready.resolve(checker);
  }

  fail(message: string): void {
    const { stage } = this.#places;
    stage.classList.remove("stale");
    stage.replaceChildren(h("section", { class: "errors" }, h("h2", {}, "The interpreter stopped"), h("p", {}, message)));
  }

  // The program.

  get files(): Source[] {
    return copy(this.#files);
  }

  open(program: Program): void {
    this.#program = program;
    this.#files = copy(program.files);
    this.#breaks = null;
    this.#view = null;
    this.#editedAt = 0;
    this.editor.element.scrollTop = 0;
    this.#places.stage.scrollTop = 0;
    this.#showFile(0);
    const invite = this.#invite();
    if (invite) this.editor.reveal(invite.place.from);
    this.#check();
  }

  #showFile(index: number): void {
    this.#active = index;
    this.editor.open(this.#files[index]?.text ?? "");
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
    this.editor.edit(edits);
    this.editor.reveal(edits[0]?.place.from ?? 0);
  }

  /** What the reader is asked to do, while the text it speaks of is there. */
  #invite(): Invite | null {
    const [file] = this.#files;
    return file && this.#program.invite ? inviteIn(file, this.#program.invite) : null;
  }

  // The checks.

  #check(): void {
    if (!this.#checker) return;
    clearTimeout(this.#patience);
    this.#places.stage.classList.add("stale");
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
        void this.#seekMends(results);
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
      invite: this.#breaks ? null : this.#invite(),
      found: same?.found ?? (bad && since > 0 ? performance.now() - since : null),
    };
    // Until it is known what to say, what was on the stage stays, greyed.
    const reads = results.opened.stage === "ready";
    const tried = results.finished || results.verdicts.every((v) => v.state !== "waiting");
    if (!reads && since > 0) {
      const ms = performance.now() - since;
      this.#patience = setTimeout(() => {
        this.#draw();
        this.#listener.answered?.({ found: "unread", ms, results });
      }, PATIENCE);
    } else if (!reads || bad || tried || this.#places.stage.childElementCount === 0) this.#draw();
    if (since === 0) return;
    // From the edit to the first answer, and to a broken check on the stage: for the reader, and for whoever measures.
    if (what === "opened") performance.measure("play:first-answer", { start: since });
    const answered = (found: Answer["found"]) => this.#listener.answered?.({ found, ms: performance.now() - since, results });
    if (bad && !same?.found) {
      performance.measure("play:first-broken", { start: since });
      answered("broken");
    } else if (reads && !bad && results.finished) answered("held");
  }

  /** What mends the broken checks is looked for when all of them are known: the workers are free, and nobody waits. */
  async #seekMends(results: Results): Promise<void> {
    for (const verdict of results.verdicts.filter(broken)) {
      const mends = await this.#checker?.mends(verdict.index);
      if (this.#view?.results !== results) return;
      if (!mends || mends.length === 0) continue;
      verdict.mends = mends;
      this.#draw();
    }
  }

  // The stage.

  #draw(): void {
    const view = this.#view;
    if (!view) return;
    const { stage } = this.#places;
    this.#place(view);
    const focused = stage.contains(document.activeElement) ? document.activeElement : null;
    const inTrace = focused?.closest(".trace");
    stage.classList.remove("stale");
    stage.replaceChildren(...drawStage(view, this.#actions));
    if (inTrace) stage.querySelector<HTMLElement>('.trace [aria-pressed="true"]')?.focus({ preventScroll: true });
    else if (focused) stage.focus({ preventScroll: true });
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

  #hear(): void {
    const { stage, heard } = this.#places;
    const parts = [...stage.querySelectorAll("h2, .verdict, .broken p:first-child")].map((e) => e.textContent);
    const text = parts.join(" ");
    if (heard.textContent !== text) heard.textContent = text;
  }

  #annotate(): void {
    const path = this.#files[this.#active]?.path;
    if (this.#view && path !== undefined) {
      const mend = (edits: Edit[]) => {
        this.editor.input.focus({ preventScroll: true });
        this.#edit(edits);
      };
      this.editor.annotate(annotate(this.#view, path, { mend, breakIt: this.#actions.breakIt }));
    }
    const bad = new Set((this.#view?.results.verdicts ?? []).filter(broken).map((v) => v.unit.place.file));
    for (const d of this.#view?.results.opened.diagnostics ?? []) if (d.severity === "error" && d.place) bad.add(d.place.file);
    const tab = (f: Source, i: number) =>
      h(
        "button",
        { type: "button", class: bad.has(f.path) ? "bad" : "", "aria-pressed": String(i === this.#active), click: () => this.#showFile(i) },
        f.path.replace(/^.*\//, "").replace(/\.slg$/, ""),
      );
    this.#places.files.replaceChildren(...(this.#files.length > 1 ? this.#files.map(tab) : []));
  }

  /** Go along the replay on the stage; false when there is none. */
  step(by: number): boolean {
    const view = this.#view;
    const replay = view && onStage(view)?.replay;
    if (!view || !replay) return false;
    this.#moment(Math.min(moments(replay).length - 1, Math.max(0, view.moment + by)));
    return true;
  }

  #key(event: KeyboardEvent): void {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    // Up and down scroll the page, but in the list of calls they move along it.
    const inTrace = event.target instanceof Element && event.target.closest(".trace") !== null;
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: inTrace ? -1 : 0, ArrowDown: inTrace ? 1 : 0 }[event.key];
    if (by && this.step(by)) event.preventDefault();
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
    this.editor.reveal(place.from);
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
    const { stage } = this.#places;
    stage.scrollTop = 0;
    stage.focus({ preventScroll: true });
    stage.scrollIntoView({ block: "nearest" });
  }

  // Breaking it.

  async breakIt(): Promise<void> {
    const checker = await this.#ready.promise;
    if (this.#breaks) {
      this.#restore(this.#breaks.before);
    } else {
      if (this.#view?.results.verdicts.some(broken))
        return this.#listener.say("It is broken already. Mend it, then see who notices the next break.");
      const before = copy(this.#files);
      const list = (await checker.breaks()) ?? [];
      if (list.length === 0) return this.#listener.say("There is nothing here to break: no rule and no function that loads.");
      const first = list.findIndex((b) => b.does === this.#program.breakFirst);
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

  putBack(): void {
    if (!this.#breaks) return;
    this.#restore(this.#breaks.before);
    this.#breaks = null;
    this.#editedAt = performance.now();
    this.#check();
  }

  #restore(files: Source[]): void {
    this.#files = copy(files);
    const top = this.editor.element.scrollTop;
    this.#showFile(this.#active);
    this.editor.element.scrollTop = top;
  }
}

export function inviteIn(file: Source, { does, text }: { does: string; text: string }): Invite | null {
  const from = file.text.indexOf(text);
  return from === -1 ? null : { does, place: { file: file.path, from, to: from + text.length } };
}

function copy(files: Source[]): Source[] {
  return files.map((f) => ({ ...f }));
}
