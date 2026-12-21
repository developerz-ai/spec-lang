// A piece of source inside a sentence, a table or a trace, in the editor's colours.

import { h } from "./dom.ts";
import { tokens } from "./highlight.ts";

export function code(source: string): HTMLElement {
  const flat = source.replace(/\s+/g, " ").trim();
  return h("code", {}, ...tokens(flat).map((t) => (t.kind === "plain" ? t.text : h("span", { class: `t-${t.kind}` }, t.text))));
}

/** A sentence in which `` `x` `` is source, as the interpreter writes its messages. */
export function prose(text: string): (Node | string)[] {
  return text.split("`").map((part, i) => (i % 2 === 1 ? code(part) : part));
}
