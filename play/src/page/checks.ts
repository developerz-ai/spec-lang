// Every check of the program, by module, with what it came to.

import { h, plural } from "./dom.ts";
import { broken, calls, type Results, type Verdict } from "./results.ts";

/** `chosen` is on the stage; a broken check and a test can take its place. */
export function drawChecks(results: Results, chosen: string | undefined, look: (verdict: Verdict) => void): HTMLElement | null {
  const { verdicts } = results;
  if (verdicts.length === 0) return null;
  const row = (v: Verdict) => {
    const { sign, tone, says, title } = state(v);
    const opens = broken(v) || v.unit.kind === "test";
    const inside = [
      h("span", { class: `sign ${tone}` }, sign),
      h("span", { class: "name" }, v.unit.name),
      h("span", { class: "says", title }, says),
    ];
    const current = v.unit.decl === chosen ? "true" : undefined;
    return h(
      "li",
      {},
      opens ? h("button", { type: "button", "aria-current": current, click: () => look(v) }, ...inside) : h("div", {}, ...inside),
    );
  };
  const modules = [...Map.groupBy(verdicts, (v) => v.unit.decl.slice(0, -v.unit.name.length - 1))];
  const lists = modules.flatMap(([module, own]) => [modules.length > 1 ? h("h4", {}, module) : null, h("ul", {}, ...own.map(row))]);
  return h("section", { class: "checks" }, h("h3", {}, "Every check"), ...lists);
}

function state(v: Verdict): { sign: string; tone: string; says: string; title?: string } {
  const checks = v.ran?.checks ?? [];
  const first = checks[0];
  if (broken(v)) {
    if (checks.some((c) => c.status === "fail")) {
      const wrong = checks.filter((c) => c.status === "fail").length;
      const n = v.ran?.replay && v.unit.kind === "law" ? calls(v.ran.replay) : 0;
      return {
        sign: "✗",
        tone: "bad",
        says: v.unit.kind === "case" ? `${wrong} of ${plural(checks.length, "row")}` : n > 0 ? `false after ${plural(n, "call")}` : "fails",
      };
    }
    return { sign: "–", tone: "blocked", says: "blocked" };
  }
  if (v.state === "waiting") return { sign: "…", tone: "busy", says: v.unit.kind === "law" ? "trying" : "running" };
  if (v.state === "holding") return { sign: "…", tone: "busy", says: `${short(first?.evidence)} so far`, title: first?.evidence };
  if (v.unit.kind === "case") return { sign: "✓", tone: "good", says: plural(checks.length, "row") };
  return { sign: "✓", tone: "good", says: v.unit.kind === "test" ? "step through" : short(first?.evidence), title: first?.evidence };
}

/** `sampled(200 traces of up to 40 steps, ...)` as `200 traces`: the row's title has it whole. */
function short(evidence = ""): string {
  const n = evidence.match(/^sampled\((\d+)( traces)?/);
  return n ? `held on ${n[1]}${n[2] ?? " values"}` : evidence;
}
