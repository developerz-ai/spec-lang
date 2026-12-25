// Names used again. The generator gives everything a name of its own, and people do not: a pattern binds what one before it
// bound, and compares where the name is still in scope. So the locals of a program that is taken get a few names, and
// each about which the checker says something gets its own back.
import type { Placed } from "./mend.ts";
import { namesOf } from "./modules.ts";
import type { Rng } from "./rng.ts";
import { isList, isValue, type Node, offsets, parts, render } from "./tree.ts";

const FEW = ["a", "b", "c", "x", "y", "w", "of_it", "was"];
/** What the generator calls a parameter, a local or what a pattern binds. */
const LOCAL = /(?<![\\\w%.])([vmwhypgni]\d+)\b/g;

/** The new name of each local that has one. */
export type Names = Map<string, string>;

/** The names that something gives to a declaration, a handler among them. */
const declared = (root: Node): Set<string> => new Set(isList(root) ? root.items.flatMap((d) => namesOf(render(d))) : []);

export function fewNames(root: Node, r: Rng): Names {
  const taken = declared(root);
  const locals = new Set([...render(root).matchAll(LOCAL)].map((m) => m[1] ?? ""));
  return new Map([...locals].filter((n) => !taken.has(n) && r.chance(0.7)).map((n) => [n, r.one(FEW)]));
}

/** The program with these names. */
export function renamed(root: Node, names: Names): Node {
  if (typeof root === "string") return root.replace(LOCAL, (own) => names.get(own) ?? own);
  if (Array.isArray(root)) return root.map((n) => renamed(n, names));
  if (isValue(root)) return { ...root, of: renamed(root.of, names) };
  return { ...root, items: root.items.map((n) => renamed(n, names)) };
}

/** Every text of the tree, and where it begins in the whole. */
function* texts(n: Node, at = 0): Generator<{ text: string; at: number }> {
  if (typeof n === "string") yield { text: n, at };
  else {
    const gap = isList(n) ? n.sep.length : 0;
    for (const part of parts(n)) {
      yield* texts(part, at);
      at += render(part).length + gap;
    }
  }
}

/** Without the new names that these errors of `renamed(root, names)` are about; `undefined` when they are about none. */
export function without(root: Node, names: Names, errors: Placed[]): Names | undefined {
  const now = renamed(root, names);
  const offset = offsets(render(now));
  const places = errors.flatMap(({ span }) => (span ? [[offset(span.start), offset(span.end)] as const] : []));
  const left = new Map(names);
  const own = [...texts(root)];
  for (const [i, { at }] of [...texts(now)].entries()) {
    let [from, before] = [at, 0];
    const was = own[i]?.text ?? "";
    for (const m of was.matchAll(LOCAL)) {
      const name = m[1] ?? "";
      from += m.index - before;
      const to = from + (names.get(name) ?? name).length;
      if (places.some(([lo, hi]) => from < hi && lo < to)) left.delete(name);
      [from, before] = [to, m.index + name.length];
    }
  }
  return left.size < names.size ? left : undefined;
}
