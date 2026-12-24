// The stage: what the checks found, said first in the author's own words, then shown call by call.

import type { Fix, Place, Replay } from "../engine/protocol.ts";
import { drawCase } from "./case.ts";
import { drawChecks } from "./checks.ts";
import { code, prose } from "./code.ts";
import { drawErrors, drawWarnings } from "./diagnostics.ts";
import { h, plural } from "./dom.ts";
import { broken, type Results, type Verdict, worst } from "./results.ts";

/** A test the reader chose to step through though it holds. */
export type Tour = { verdict: Verdict; replay: Replay };

/** A wrong edit: what it does, the text that was there, and where in which file. */
export type Broke = { does: string; was: string; place: Place };

/** The first wrong edit, where the page asks the reader to make it, and what its button says. */
export type Invite = { does: string; place: Place };

export type View = {
  results: Results;
  /** The broken unit the reader chose. */
  wanted: string | null;
  tour: Tour | null;
  /** The chosen moment of the replay on the stage. */
  moment: number;
  /** The wrong edit the page made, when it was asked to. */
  broke: Broke | null;
  invite: Invite | null;
  /** From the last edit to the first broken check, in milliseconds. */
  found: number | null;
};

export type Actions = {
  moment(index: number): void;
  fix(fix: Fix): void;
  look(verdict: Verdict): void;
  breakIt(): void;
  putBack(): void;
};

/** What is on the stage: a test being stepped through, or the worst broken check. */
export function onStage(view: View): { verdict: Verdict; replay: Replay | null } | null {
  if (view.tour) return view.tour;
  const verdict = worst(view.results, view.wanted);
  return verdict && { verdict, replay: verdict.ran?.replay ?? null };
}

export function drawStage(view: View, act: Actions): Node[] {
  const { results } = view;
  if (results.opened.stage !== "ready") return [drawErrors(results.opened, act.fix)];
  const shown = onStage(view);
  const parts: (Node | null)[] = [view.broke ? drawBroke(view.broke.does, results, act) : null];
  if (shown) parts.push(...drawCase(view, shown, act));
  else if (!view.broke) parts.push(drawHolds(view, act));
  parts.push(drawChecks(results, shown?.verdict.unit.decl, act.look), drawWarnings(results.opened.diagnostics, act.fix));
  return parts.filter((p) => p !== null);
}

/** The page broke the program: who noticed? */
function drawBroke(does: string, results: Results, act: Actions): HTMLElement {
  const caught = results.verdicts.filter(broken);
  const names = caught.flatMap((v, i) => [i === 0 ? "" : ", ", h("strong", {}, v.unit.name)]);
  const said =
    caught.length > 0
      ? ["Caught by ", ...names, "."]
      : results.finished
        ? ["Nobody noticed. Either no check speaks about this line, or the edit changes nothing."]
        : ["Looking for a check that notices…"];
  return h(
    "section",
    { class: "broken" },
    h("p", {}, "Broken on purpose: ", ...prose(does), ". ", ...said),
    h(
      "p",
      { class: "actions" },
      h("button", { type: "button", click: act.putBack }, "Put it back ", h("kbd", {}, "u")),
      h("button", { type: "button", click: act.breakIt }, "Break it another way ", h("kbd", {}, "b")),
    ),
  );
}

/** Nothing is broken: what that rests on, and the way to test it. */
function drawHolds({ results, invite }: View, act: Actions): HTMLElement {
  const { verdicts, finished } = results;
  if (verdicts.length === 0) {
    return h(
      "section",
      { class: "holds" },
      h("h2", {}, "Nothing to check"),
      h("p", {}, "It reads and it checks. Add a ", code("test"), " or a ", code("law"), " and it runs as you type."),
    );
  }
  const laws = verdicts.filter((v) => v.unit.kind === "law").length;
  const rest = verdicts.length - laws;
  const counts = [laws > 0 && plural(laws, "law"), rest > 0 && plural(rest, laws > 0 ? "other check" : "check")]
    .filter(Boolean)
    .join(" and ");
  const waiting = verdicts.filter((v) => v.state !== "done").length;
  return h(
    "section",
    { class: "holds" },
    h("h2", {}, finished ? "Nothing broke it" : "Trying to break it"),
    h(
      "p",
      {},
      finished
        ? laws > 0
          ? `${counts} held. For a law that means many random runs, not a proof.`
          : `${counts} passed.`
        : `${verdicts.length - waiting} of ${verdicts.length} done, and no broken one so far.`,
    ),
    finished &&
      h(
        "p",
        { class: "actions" },
        h("button", { type: "button", class: "loud", click: act.breakIt }, invite?.does ?? "Break it for me", " ", h("kbd", {}, "b")),
      ),
  );
}
