// One check on the stage: its claim in the author's words, why it is false, and the calls that show it.

import type { Diagnostic, Element, Replay, Why } from "../engine/protocol.ts";
import { code, prose } from "./code.ts";
import { drawFixes, drawMends, message, sentence } from "./diagnostics.ts";
import { h, plural } from "./dom.ts";
import { calls, diagnosticOf, search, type Verdict } from "./results.ts";
import type { Actions, View } from "./stage.ts";
import { drawTrace, drawWorld, moments } from "./trace.ts";

export function drawCase(view: View, shown: { verdict: Verdict; replay: Replay | null }, act: Actions): (Node | null)[] {
  const { verdict, replay } = shown;
  const { unit } = verdict;
  const headline = h("h2", { class: unit.why ? "claim" : "claim named" }, unit.why ? sentence(unit.why) : unit.name);
  const diagnostic = view.tour ? null : diagnosticOf(verdict);
  return [
    h(
      "header",
      { class: view.tour ? "case tour" : "case" },
      headline,
      h("p", { class: "verdict" }, ...says(view, verdict, replay, diagnostic)),
    ),
    view.tour ? null : drawMends(verdict.mends ?? [], act.fix),
    replay?.why ? drawWhy(replay.why, replay.with) : null,
    unit.kind === "case" ? drawTable(verdict) : null,
    replay && replay.steps.length > 0 ? drawReplay(replay, view.moment, act) : null,
    diagnostic ? drawFixes(diagnostic, act.fix) : null,
  ];
}

function says(view: View, verdict: Verdict, replay: Replay | null, d: Diagnostic | null): (Node | string)[] {
  if (!d) return [h("b", {}, "Holds."), " Step through it call by call."];
  const after = view.found === null ? "" : ` Found ${Math.max(1, Math.round(view.found))} ms after the edit`;
  if (d.severity === "blocked" || d.code === "F-BLOCKED") return [h("b", { class: "blocked" }, "Blocked."), " ", ...message(d)];
  switch (verdict.unit.kind) {
    case "law": {
      // No trace to show when a call stopped the law from being judged: the notes name the call.
      if (!replay) return [h("b", {}, "Broken."), " ", ...message(d), ...during(d)];
      const n = calls(replay);
      const how = search(d);
      const drawn = how && how.from > n ? `on random trace ${how.trace}, cut down from ${plural(how.from, "call")}.` : "";
      return [
        h("b", {}, n === 0 ? "False before any call." : `False after ${plural(n, "call")}.`),
        after ? `${after}, ${drawn || "on a random trace."}` : drawn && ` Found ${drawn}`,
      ];
    }
    case "case": {
      const checks = verdict.ran?.checks ?? [];
      const wrong = checks.filter((c) => c.status !== "pass").length;
      return [h("b", {}, `${wrong} of ${plural(checks.length, "row")} ${wrong === 1 ? "disagrees" : "disagree"}.`)];
    }
    default: {
      const args = replay?.with.map((w) => `${w.name} = ${w.text}`).join(", ");
      const gave =
        d.expected !== undefined && d.found !== undefined
          ? [" Expected ", code(d.expected), ", got ", code(d.found), "."]
          : d.saw
            ? d.saw.flatMap((line) => [" ", code(line)])
            : [" ", ...message(d), ...during(d)];
      return [h("b", {}, args ? `False for ${args}.` : "It fails."), ...gave];
    }
  }
}

/** The call a check stopped in, and that a page has less room for recursion than a command line. */
function during(d: Diagnostic): (Node | string)[] {
  const call = d.notes.find((n) => n.startsWith("while running "))?.slice("while running ".length);
  const deep = /nested \d+ deep/.test(d.message);
  return [
    ...(call ? [" It was running ", code(call), "."] : []),
    deep ? " A browser has room for far less recursion than the command line." : "",
  ];
}

/** The claim that is false, with what each side came to written under it. */
function drawWhy(why: Why, params: Replay["with"]): HTMLElement {
  const parts: (Node | string)[] = [];
  let rest = flat(why.claim);
  for (const side of why.sides) {
    const text = flat(side.text);
    const at = rest.indexOf(text);
    if (at === -1 || side.value === undefined) continue;
    if (at > 0) parts.push(h("span", { class: "between" }, code(rest.slice(0, at))));
    parts.push(h("span", { class: "side" }, code(text), h("span", { class: side.value.length > 16 ? "came long" : "came" }, side.value)));
    rest = rest.slice(at + text.length);
  }
  if (rest) parts.push(h("span", { class: "between" }, code(rest)));
  const phrases = [...why.at.map(place), ...params.map((p) => ["with ", code(`${p.name} = ${p.text}`)])];
  for (const claim of why.given) phrases.push(["where ", code(claim), " holds"]);
  const where = phrases.flatMap((phrase, i): (Node | string)[] => (i === 0 ? phrase.map(upper) : [", ", ...phrase]));
  return h(
    "div",
    { class: "why" },
    h("p", { class: "where" }, ...where, where.length > 0 ? ":" : ""),
    h("p", { class: "sides" }, ...parts),
  );
}

function upper(part: Node | string, i: number): Node | string {
  return i === 0 && typeof part === "string" ? part.charAt(0).toUpperCase() + part.slice(1) : part;
}

/** Where an `all` failed, in words. */
function place(at: Element): (Node | string)[] {
  if ("step" in at) return [`at call ${at.step}`];
  if ("world" in at) return [at.world === 0 ? "at the start" : `after call ${at.world}`];
  return ["for ", code(`${at.name} = ${at.value}`)];
}

function flat(text: string): string {
  return text.replace(/\s+/g, " ").trim();
}

function drawTable(verdict: Verdict): HTMLElement {
  const rows = (verdict.ran?.checks ?? []).map((c) => {
    const ok = c.status === "pass";
    const gave = c.diagnostic?.found ? ["gave ", code(c.diagnostic.found)] : c.diagnostic ? prose(c.diagnostic.message) : [];
    return h(
      "tr",
      { class: ok ? "same" : "wrong" },
      h("td", {}, code(c.label)),
      h("td", {}, h("span", { class: "sign" }, ok ? "✓" : "✗"), " ", ...gave),
    );
  });
  return h("table", { class: "cases" }, h("tbody", {}, ...rows));
}

function drawReplay(replay: Replay, chosen: number, act: Actions): HTMLElement {
  const all = moments(replay);
  const moment = all[Math.min(chosen, all.length - 1)];
  if (!moment) throw new Error("a replay has at least its start");
  const step = (by: number) => act.moment(Math.min(all.length - 1, Math.max(0, chosen + by)));
  const title = moment.step === -1 ? "At the start" : "Before and after";
  return h(
    "div",
    { class: "replay" },
    h(
      "div",
      { class: "calls" },
      drawTrace(replay, chosen, act.moment),
      h(
        "p",
        { class: "actions" },
        h("button", { type: "button", disabled: chosen === 0, click: () => step(-1) }, "Back ", h("kbd", {}, "←")),
        h("button", { type: "button", disabled: chosen === all.length - 1, click: () => step(1) }, "Next ", h("kbd", {}, "→")),
        h("span", { class: "count" }, `${chosen + 1} of ${all.length}`),
      ),
    ),
    h("aside", {}, h("h3", {}, title), drawWorld(moment)),
  );
}
