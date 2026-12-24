// What the interpreter has against the text itself: errors, warnings, and the edits it suggests.

import type { Diagnostic, Fix, Opened } from "../engine/protocol.ts";
import { prose } from "./code.ts";
import { h } from "./dom.ts";

export type Mend = (fix: Fix) => void;

/** A diagnostic's message as a sentence. */
export function message(d: Diagnostic): (Node | string)[] {
  return prose(sentence(d.message));
}

/** `a transfer makes no money` as a sentence of its own. Source at the start keeps its case. */
export function sentence(text: string): string {
  return `${upper(text)}${/[.!?]$/.test(text) ? "" : "."}`;
}

const upper = (text: string): string => `${text.charAt(0).toUpperCase()}${text.slice(1)}`;

export function drawErrors({ stage, diagnostics }: Opened, mend: Mend): HTMLElement {
  return h(
    "section",
    { class: "errors" },
    h("h2", {}, stage === "parse" ? "It does not read yet" : "It reads, but does not check"),
    ...diagnostics.map((d) =>
      h(
        "div",
        { class: "error" },
        h("p", {}, ...message(d)),
        d.code === "E-UNSUPPORTED" && h("p", { class: "code" }, "The language has this form; the interpreter does not run it yet."),
        drawFixes(d, mend),
        h("p", { class: "code" }, d.code),
      ),
    ),
  );
}

export function drawWarnings(diagnostics: Diagnostic[], mend: Mend): HTMLElement | null {
  if (diagnostics.length === 0) return null;
  const one = (d: Diagnostic) => h("li", {}, h("p", {}, ...message(d)), drawFixes(d, mend));
  return h("section", { class: "warnings" }, h("h3", {}, "Tidy up"), h("ul", {}, ...diagnostics.map(one)));
}

export function drawFixes(d: Diagnostic, mend: Mend): HTMLElement | null {
  // Several answers are a question the interpreter cannot settle.
  return drawList(d.fixes, d.fixes.length > 1 ? "Which is it?" : "", mend);
}

/** Edits that were tried: the check passes with each, and no other one fails. */
export function drawMends(mends: Fix[], mend: Mend): HTMLElement | null {
  return drawList(mends, `${mends.length > 1 ? "Each of these mends it" : "This mends it"}, and every other check stays green`, mend);
}

function drawList(fixes: Fix[], title: string, mend: Mend): HTMLElement | null {
  if (fixes.length === 0) return null;
  const fix = (f: Fix) =>
    f.edits.length === 0
      ? h("li", {}, ...prose(sentence(f.does)))
      : h("li", {}, h("button", { type: "button", click: () => mend(f) }, ...prose(upper(f.does))));
  return h("div", { class: "fixes" }, title && h("h3", {}, title), h("ul", {}, ...fixes.map(fix)));
}
