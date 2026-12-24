// The smallest program that still shows what a big one showed: parts are left out, and values become a part of
// themselves or the least of their type, by the tree and never by the line.
import { isList, isValue, list, type Node, type Path, parts, put, render, type Value, walk } from "./tree.ts";

/** The values of type `ty` right under a node, without what they hold themselves. */
function* within(n: Node, ty: string): Generator<Value> {
  for (const p of parts(n)) {
    if (isValue(p) && p.ty === ty) yield p;
    else yield* within(p, ty);
  }
}

/** The lists of one kind right under a node. */
function* lists(n: Node, kind: string): Generator<Node[]> {
  for (const p of parts(n)) {
    if (isList(p) && p.kind === kind) yield p.items;
    else yield* lists(p, kind);
  }
}

/** Every smaller number, text or range end that is worth a try for one written out. */
function smaller(text: string): string[] {
  const number = /^\(?(-?)(\d+)(\.\d+)?([A-Za-z]\w*)?\)?$/.exec(text);
  if (number !== null) {
    const [, sign = "", whole = "0", rest = "", unit = ""] = number;
    const half = (BigInt(whole) / 2n).toString();
    const tries = [`1${unit}`, `2${unit}`, `${half}${unit}`, `${whole}${unit}`, `${half}.0${unit}`, `${whole}.0${unit}`];
    return tries.map((t) => (sign === "" ? t : `(-${t})`)).concat(sign === "" ? [] : [`${whole}${rest}${unit}`]);
  }
  const quoted = /^"((?:[^"\\{]|\\u\{\w+\}|\\.)*)"$/.exec(text);
  if (quoted === null) return [];
  const letters = quoted[1]?.match(/\\u\{\w+\}|\\.|[^\\]/gu) ?? [];
  return letters.length > 1 ? letters.map((_, i) => `"${letters.filter((_, k) => k !== i).join("")}"`) : ['"a"'];
}

/** Every program with one cut, the smallest first. */
export function cuts(root: Node): Node[] {
  const found = new Map<string, Node>();
  const whole = render(root);
  const offer = (path: Path, node: Node): void => {
    const now = put(root, path, node);
    const text = render(now);
    if (text.length < whole.length || (text.length === whole.length && text < whole)) found.set(text, now);
  };
  for (const { node, path } of walk(root)) {
    if (isValue(node)) {
      const text = render(node);
      if (text !== node.least) offer(path, { ...node, of: node.least });
      for (const part of within(node, node.ty)) offer(path, part);
      if (typeof node.of === "string") for (const s of smaller(text)) offer(path, { ...node, of: s });
    } else if (isList(node)) {
      const { items, keep, kind, sep } = node;
      for (let n = items.length - keep; n >= 1; n = Math.floor(n / 2))
        for (let i = 0; i < items.length; i += n) {
          const left = items.filter((_, k) => k < i || k >= i + n);
          if (left.length >= keep) offer(path, list(kind, sep, left, keep));
        }
      if (kind !== "")
        for (const [i, item] of items.entries())
          for (const inner of lists(item, kind))
            offer(path, list(kind, sep, [...items.slice(0, i), ...inner, ...items.slice(i + 1)], keep));
    }
  }
  return [...found].sort(([a], [b]) => a.length - b.length || (a < b ? -1 : 1)).map(([, n]) => n);
}

/**
 * Cuts for as long as `holds` says that a smaller program shows the same, and it is not `late`. It is asked of `width`
 * programs at once.
 */
export async function shrink(
  root: Node,
  holds: (some: Node[]) => Promise<boolean[]>,
  width: number,
  late: () => boolean = () => false,
): Promise<Node> {
  let best = root;
  const known = new Set<string>();
  for (;;) {
    const next = cuts(best).filter((n) => !known.has(render(n)));
    let better: Node | undefined;
    for (let i = 0; i < next.length && better === undefined && !late(); i += width) {
      const some = next.slice(i, i + width);
      for (const n of some) known.add(render(n));
      const held = await holds(some);
      better = some.find((_, k) => held[k]);
    }
    if (better === undefined) return best;
    best = better;
  }
}
