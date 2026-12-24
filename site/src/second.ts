// One second as a line, and on it where the answers to the reader's own edits landed. What it says was measured in this
// page, from the edit until the answer was on it.

import type { Answer, Listener } from "../../play/src/page/board.ts";
import { find, h, plural } from "../../play/src/page/dom.ts";
import { broken, type Results } from "../../play/src/page/results.ts";

/** So many of the last answers stay on the line. */
const KEPT = 8;

/** Where on the line an answer stands, in percent: later than a second stands at its end. */
export const at = (ms: number): number => Math.min(100, ms / 10);

export const rounded = (ms: number): string => (ms < 1000 ? `${Math.max(1, Math.round(ms))} ms` : `${(ms / 1000).toFixed(1)} s`);

const SIGN: Record<Answer["found"], string> = { broken: "✗", held: "✓", unread: "?" };

/** What an answer was, in words. */
export function sentence({ found, ms, results }: Answer): string {
  const time = rounded(ms);
  switch (found) {
    case "broken": {
      const names = results.verdicts.filter(broken).map((v) => v.unit.name);
      return `${names.join(", ")} broke ${time} after your edit.`;
    }
    case "held":
      return `Everything held, ${time} after your edit.`;
    case "unread":
      return `It does not read: known ${time} after your edit.`;
  }
}

/** The tests that did not notice what broke. Only who knows every check can count them. */
export function unmoved(results: Results): string {
  if (!results.finished || !results.verdicts.some(broken)) return "";
  const kept = results.verdicts.filter((v) => v.unit.kind === "test" && !broken(v)).length;
  return kept > 0 ? `${plural(kept, "test")} still ${kept === 1 ? "passes" : "pass"}.` : "";
}

export function startSecond(): Required<Pick<Listener, "answered" | "finished">> {
  const [marks, says] = [find("#marks"), find("#measured")];
  const missed = h("strong", {});
  return {
    answered: (answer) => {
      const mark = h("li", { class: `landed on-${answer.found}`, title: sentence(answer) }, h("b", {}, SIGN[answer.found]));
      mark.style.setProperty("--at", `${at(answer.ms)}%`);
      marks.append(mark);
      while (marks.childElementCount > KEPT) marks.firstElementChild?.remove();
      missed.textContent = "";
      const measured = "Timed in this page just now. Nothing was built, started or installed.";
      says.replaceChildren(h("strong", {}, sentence(answer)), " ", missed, ` ${measured}`);
    },
    finished: (results) => {
      missed.textContent = unmoved(results);
    },
  };
}
