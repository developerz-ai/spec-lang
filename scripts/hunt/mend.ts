// A drawn program that the checker refuses is cut where the diagnostics point, until it is taken: what a program may
// say is known to the checker, and a generator that knew all of it would be a second one.
import type { Diagnostic } from "../corpus/reply.ts";
import { isList, isValue, list, type Node, type Path, parts, put, render } from "./tree.ts";

type Span = { start: { line: number; col: number }; end: { line: number; col: number } };
export type Placed = Diagnostic & { span?: Span | null };
type Held = { path: Path; node: Node; from: number; to: number };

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

/** The program without what its errors are about: a value becomes the least of its type, or a part goes. */
export function mended(root: Node, errors: Placed[], hard: boolean): Node | undefined {
  const text = render(root);
  const lines = [0];
  for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) lines.push(i + 1);
  // Columns count characters and offsets count units of UTF-16.
  const offset = (p: { line: number; col: number }): number => {
    const begin = lines[p.line - 1] ?? 0;
    return begin + [...text.slice(begin, lines[p.line] ?? text.length)].slice(0, p.col - 1).join("").length;
  };
  const cuts: { path: Path; now: Node; from: number; to: number }[] = [];
  for (const { span } of errors) {
    if (!span) continue;
    const held = around(root, offset(span.start), offset(span.end)).reverse();
    const cut = held.flatMap((h, i): typeof cuts => {
      const outer = held[i + 1];
      if (!hard && isValue(h.node) && render(h.node) !== h.node.least) return [{ ...h, now: { ...h.node, of: h.node.least } }];
      if (outer === undefined || !isList(outer.node) || outer.node.items.length <= outer.node.keep) return [];
      const { items, kind, sep, keep } = outer.node;
      return [
        {
          ...outer,
          now: list(
            kind,
            sep,
            items.filter((x) => x !== h.node),
            keep,
          ),
        },
      ];
    })[0];
    if (cut !== undefined && cuts.every((c) => cut.to <= c.from || c.to <= cut.from)) cuts.push(cut);
  }
  if (cuts.length === 0) return undefined;
  return cuts.reduce((n, c) => put(n, c.path, c.now), root);
}
