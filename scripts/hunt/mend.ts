// A drawn program that the checker refuses is cut where the diagnostics point, until it is taken: what a program may
// say is known to the checker, and a generator that knew all of it would be a second one.
import type { Diagnostic } from "../corpus/reply.ts";
import { isList, isValue, list, type Node, offsets, type Path, parts, put, render } from "./tree.ts";

type Span = { start: { line: number; col: number }; end: { line: number; col: number } };
export type Placed = Diagnostic & { span?: Span | null };
type Held = { path: Path; node: Node; from: number; to: number };
type Cut = { path: Path; now: Node; from: number; to: number };

/** The kind of the list that has `pub` and what a `pub` declaration owes: what it uses and how it fails. */
export const HEAD = "head";
const OWED = /^@(?:uses|fails)\(.*\)$/;

/** The nodes whose text holds `from..to`, the outermost first. */
function around(root: Node, from: number, to: number): Held[] {
  const out: Held[] = [];
  let [node, path, start]: [Node, Path, number] = [root, [], 0];
  for (;;) {
    out.push({ path, node, from: start, to: start + render(node).length });
    const gap = isList(node) ? node.sep.length : 0;
    let at = start;
    let next: [Node, Path, number] | undefined;
    for (const [i, part] of parts(node).entries()) {
      const end = at + render(part).length;
      if (at <= from && to <= end && typeof part !== "string") next = [part, [...path, i], at];
      at = end + gap;
    }
    if (next === undefined) return out;
    [node, path, start] = next;
  }
}

/** The declaration that `held` ends in, the innermost first, with the note that the checker misses, as it offers it. */
function owed(held: Held[], { code, expected = "" }: Placed): Cut | undefined {
  if (!/^E-(?:EFFECT|FAIL)-UNDECLARED$/.test(code) || !OWED.test(expected)) return undefined;
  for (const { path, node, from, to } of held) {
    const i = isList(node) ? -1 : parts(node).findIndex((p) => isList(p) && p.kind === HEAD && p.items.length > 0);
    const head = parts(node)[i];
    if (head === undefined || !isList(head)) continue;
    const note = expected.slice(0, expected.indexOf("("));
    const others = head.items.filter((x) => !render(x).startsWith(note));
    return { path: [...path, i], now: { ...head, items: [[`${expected}\n`], ...others] }, from, to };
  }
  return undefined;
}

/** The innermost of `held` that can be less: a value becomes the least of its type, unless `hard`, or a part goes. */
function less(held: Held[], hard: boolean): Cut | undefined {
  for (const [i, h] of held.entries()) {
    const outer = held[i + 1];
    if (!hard && isValue(h.node) && render(h.node) !== h.node.least) return { ...h, now: { ...h.node, of: h.node.least } };
    if (outer === undefined || !isList(outer.node) || outer.node.items.length <= outer.node.keep) continue;
    const { items, kind, sep, keep } = outer.node;
    const others = items.filter((x) => x !== h.node);
    return { ...outer, now: list(kind, sep, others, keep) };
  }
  return undefined;
}

/** The program without what its errors are about, and with what a `pub` declaration has to say. */
export function mended(root: Node, errors: Placed[], hard: boolean): Node | undefined {
  const offset = offsets(render(root));
  const cuts: Cut[] = [];
  for (const error of errors) {
    const { span } = error;
    if (!span) continue;
    const held = around(root, offset(span.start), offset(span.end)).reverse();
    const cut = owed(held, error) ?? less(held, hard);
    if (cut !== undefined && cuts.every((c) => cut.to <= c.from || c.to <= cut.from)) cuts.push(cut);
  }
  if (cuts.length === 0) return undefined;
  return cuts.reduce((n, c) => put(n, c.path, c.now), root);
}
