// A counterexample as moments: where it starts, each call, and each statement inside a call. One moment is chosen; the
// world is drawn as it was before it and after it, and the editor shows its line.

import type { Place, Replay, Step, World } from "../engine/protocol.ts";
import { code, prose } from "./code.ts";
import { h } from "./dom.ts";
import { type Compared, compare, type Pair } from "./worlds.ts";

export type Moment = { step: number; line: number | null; place: Place | null; before: World; after: World; says: string };

export function moments(replay: Replay): Moment[] {
  const out: Moment[] = [{ step: -1, line: null, place: null, before: replay.start, after: replay.start, says: start(replay) }];
  let world = replay.start;
  for (const [i, step] of replay.steps.entries()) {
    out.push({ step: i, line: null, place: step.place, before: world, after: step.world, says: step.call });
    let inner = world;
    for (const [j, line] of step.inside.entries()) {
      out.push({ step: i, line: j, place: line.place, before: inner, after: line.world, says: line.text });
      inner = line.world;
    }
    world = step.world;
  }
  return out;
}

function start(replay: Replay): string {
  if (replay.from === "given") return "the world its `@given` sets";
  if (replay.from === "initial") return "the initial world";
  return "a random world the types and the laws allow";
}

/** Where to look first: the call that broke it, else the last one. */
export function firstLook(replay: Replay): number {
  const all = moments(replay);
  const broke = all.findIndex((m) => m.line === null && replay.steps[m.step]?.broke);
  return broke === -1 ? all.length - 1 : broke;
}

export function drawTrace(replay: Replay, chosen: number, choose: (moment: number) => void): HTMLElement {
  const all = moments(replay);
  const row = (moment: Moment, i: number) => {
    const step = replay.steps[moment.step];
    const kind = moment.step === -1 ? "origin" : moment.line === null ? "call" : "inner";
    const classes = ["moment", kind, step?.broke && moment.line === null ? "broke" : "", step?.lead ? "lead" : ""]
      .filter(Boolean)
      .join(" ");
    return h(
      "li",
      { class: classes },
      h(
        "button",
        { type: "button", "aria-pressed": i === chosen ? "true" : "false", tabindex: i === chosen ? 0 : -1, click: () => choose(i) },
        h("span", { class: "what" }, ...(moment.step === -1 ? prose(moment.says) : [code(moment.says)])),
        h("span", { class: "came" }, ...outcome(moment, step)),
      ),
    );
  };
  return h("ol", { class: "trace" }, ...all.map(row));
}

/** What a moment came to: a call its reply, a statement what it bound or changed. */
function outcome(moment: Moment, step: Step | undefined): (Node | string)[] {
  if (!step) return [];
  if (moment.line === null) {
    if (!step.reply) return [];
    const { ok, text } = step.reply;
    return [h("span", { class: ok ? "reply ok" : "reply refused" }, ok && text === "()" ? "ok" : text)];
  }
  const { bound, failed } = step.inside[moment.line] ?? {};
  if (failed) return [h("span", { class: "reply refused" }, failed)];
  if (bound) return [code(bound)];
  return compare(moment.before, moment.after).flatMap((cell) =>
    cell.rows.filter((r) => r.change !== "same").map((r) => drawChange(cell, r)),
  );
}

/** `balance[Bob] 1 → 2`. */
function drawChange(cell: Compared, pair: Pair): HTMLElement {
  const where = pair.key === undefined ? cell.name : `${cell.name}[${pair.key}]`;
  const field = onlyField(pair);
  const [was, is] = field ? [field.was, field.is] : [pair.before?.text, pair.after?.text];
  return h(
    "span",
    { class: "change" },
    h("span", { class: "where" }, field ? `${where}.${field.name}` : where),
    " ",
    was !== undefined && h("del", {}, was),
    was !== undefined && " → ",
    is === undefined ? "gone" : h("ins", {}, is),
  );
}

/** The one field that differs, when a record changed in one field. */
function onlyField(pair: Pair): { name: string; was: string; is: string } | null {
  const [before, after] = [pair.before, pair.after];
  if (!before?.fields || !after?.fields || before.head !== after.head) return null;
  const differ = after.fields.flatMap((f, i) => {
    const was = before.fields?.[i]?.text ?? "";
    return was === f.text ? [] : [{ name: f.name, was, is: f.text }];
  });
  return differ.length === 1 ? (differ[0] ?? null) : null;
}

/** The world around a moment: every place, with what changed marked. */
export function drawWorld(moment: Moment): HTMLElement {
  const cells = compare(moment.before, moment.after);
  const several = new Set(cells.map((c) => c.owner)).size > 1;
  return h("div", { class: "world" }, ...cells.map((cell) => drawCell(cell, several)));
}

function drawCell(cell: Compared, several: boolean): HTMLElement {
  // `board.tasks` for the state of `todo.board`, as a call of its rules reads.
  const owner = several && h("span", { class: "owner" }, `${cell.owner.split(".").at(-1)}.`);
  const name = h("h4", {}, owner, cell.name);
  if (cell.rows.length === 0) return h("div", { class: "cell" }, name, h("p", { class: "empty" }, "empty"));
  const row = (pair: Pair) =>
    h("tr", { class: pair.change }, pair.key !== undefined && h("th", { scope: "row" }, pair.key), h("td", {}, ...drawValue(pair)));
  return h("div", { class: "cell" }, name, h("table", {}, h("tbody", {}, ...cell.rows.map(row))));
}

/** One value as it was and as it is: a record that keeps its shape once, with the fields that differ marked in it. */
function drawValue({ change, before, after }: Pair): (Node | string)[] {
  if (change === "same") return [after?.text ?? ""];
  const old = before?.fields;
  if (after?.fields && old && before.head === after.head) {
    const fields = after.fields.flatMap((f, i): (Node | string)[] => {
      const was = old[i]?.text;
      const name = i === 0 ? "" : `, ${f.name}: `;
      return was === f.text || was === undefined ? [name + f.text] : [name, h("del", {}, was), " ", h("ins", {}, f.text)];
    });
    return [`${after.head}(`, ...fields, ")"];
  }
  return [before ? h("del", {}, before.text) : "", before && after ? " " : "", after ? h("ins", {}, after.text) : ""];
}
