// What the checks found, as notes in the text of one file.

import type { Diagnostic, Edit, Fix } from "../engine/protocol.ts";
import type { Lens, Notes, Status } from "./editor.ts";
import { broken, type Verdict } from "./results.ts";
import { onStage, type View } from "./stage.ts";
import { moments } from "./trace.ts";

/** What the buttons in the text do. */
export type Marginal = { mend(edits: Edit[]): void; breakIt(): void };

export function annotate(view: View, path: string, act: Marginal): Notes {
  const notes: Notes = { marks: [], lenses: [], statuses: [] };
  if (view.broke?.place.file === path) {
    const { place, was } = view.broke;
    notes.marks.push({ from: place.from, to: place.to, tone: "edited" });
    notes.lenses.push({ at: place.from, tone: "warn", text: place.from === place.to ? `gone: ${flat(was)}` : `was ${flat(was)}` });
  }
  if (view.invite?.place.file === path) {
    const { does, place } = view.invite;
    notes.lenses.push({ at: place.from, tone: "ask", text: "", fix: { does, title: does, apply: act.breakIt } });
  }
  for (const d of view.results.opened.diagnostics) add(notes, d, path, act.mend);
  for (const v of view.results.verdicts) {
    for (const c of v.ran?.checks ?? []) if (c.diagnostic) add(notes, c.diagnostic, path, act.mend, v.mends?.[0]);
    if (v.unit.place.file === path) notes.statuses.push(status(v));
  }
  const shown = onStage(view);
  const now = shown?.replay ? moments(shown.replay)[view.moment]?.place : null;
  if (now?.file === path) notes.marks.push({ from: now.from, to: now.to, tone: "now" });
  return notes;
}

/** `tried`: an edit that mends it, for one that knows none of its own. */
function add(notes: Notes, d: Diagnostic, path: string, mend: (edits: Edit[]) => void, tried?: Fix): void {
  if (d.place?.file !== path) return;
  const tone = d.severity === "warning" ? "warn" : "bad";
  // A law is false as a whole, and the stage says why: no line under its text.
  if (d.code !== "F-LAW") notes.marks.push({ from: d.place.from, to: Math.max(d.place.to, d.place.from + 1), tone });
  const fix = d.fixes.find((f) => f.edits.length > 0) ?? tried;
  notes.lenses.push({
    at: d.place.from,
    tone,
    text: says(d),
    fix: fix && { does: label(fix), title: plain(fix.does), apply: () => mend(fix.edits) },
  });
}

function says(d: Diagnostic): string {
  if (d.code === "F-LAW") return "false";
  if (d.saw) return d.saw.join(", ");
  return d.code.startsWith("F-") && d.found !== undefined ? `gave ${d.found}` : plain(d.message);
}

/** The text a fix puts in, when it is short: the line already shows what it replaces. */
function label(fix: Fix): Lens["text"] {
  const text = flat(fix.edits.map((e) => e.text).join(" "));
  if (text === "") return "delete it";
  return text.length <= 24 ? text : `${text.slice(0, 23)}…`;
}

function plain(message: string): string {
  return message.replaceAll("`", "");
}

function flat(text: string): string {
  return text.replace(/\s+/g, " ").trim();
}

function status(v: Verdict): Status {
  const at = v.unit.place.from;
  if (broken(v)) return { at, tone: v.ran?.checks.some((c) => c.status === "fail") ? "bad" : "blocked", title: "broken" };
  if (v.state === "done") return { at, tone: "good", title: "holds" };
  return { at, tone: "busy", title: "still trying" };
}
