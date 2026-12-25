// A generated program as a tree that knows which part is a value of which type and what may be left out, so that the
// shrinker cuts where the language does and not where a line ends.

/** A value of type `ty`; `least` is the smallest text that is one too. */
export type Value = { ty: string; least: string; of: Node };
/** Parts that may be left out one by one, down to `keep`. Parts of one `kind` may stand in each other's lists. */
export type List = { kind: string; sep: string; keep: number; items: Node[] };
export type Node = string | Value | List | Node[];

export const isValue = (n: Node): n is Value => typeof n === "object" && "of" in n;
export const isList = (n: Node): n is List => typeof n === "object" && "items" in n;

export function render(n: Node): string {
  if (typeof n === "string") return n;
  if (Array.isArray(n)) return n.map(render).join("");
  return isValue(n) ? render(n.of) : n.items.map(render).join(n.sep);
}

export const list = (kind: string, sep: string, items: Node[], keep = 0): List => ({ kind, sep, items, keep });

/** The parts right under a node. */
export function parts(n: Node): Node[] {
  if (typeof n === "string") return [];
  if (Array.isArray(n)) return n;
  return isValue(n) ? [n.of] : n.items;
}

/** The node with other parts right under it. */
function rebuilt(n: Node, now: Node[]): Node {
  if (typeof n === "string") return n;
  if (Array.isArray(n)) return now;
  return isValue(n) ? { ...n, of: now[0] ?? "" } : { ...n, items: now };
}

export type Path = number[];

export const at = (n: Node, path: Path): Node => path.reduce((m, i) => parts(m)[i] ?? "", n);

/** The tree with another node at `path`. */
export function put(n: Node, path: Path, node: Node): Node {
  const [first, ...rest] = path;
  if (first === undefined) return node;
  return rebuilt(
    n,
    parts(n).map((p, i) => (i === first ? put(p, rest, node) : p)),
  );
}

/** Every node of the tree with its path, a node before its parts. */
export function* walk(n: Node, path: Path = []): Generator<{ node: Node; path: Path }> {
  yield { node: n, path };
  for (const [i, p] of parts(n).entries()) yield* walk(p, [...path, i]);
}

/** Where a place that a diagnostic names, by line and column, is in `text`. */
export function offsets(text: string): (p: { line: number; col: number }) => number {
  const lines = [0];
  for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) lines.push(i + 1);
  // Columns count characters and offsets count units of UTF-16.
  return ({ line, col }) => {
    const begin = lines[line - 1] ?? 0;
    return begin + [...text.slice(begin, lines[line] ?? text.length)].slice(0, col - 1).join("").length;
  };
}
