// A program in two modules: what needs no state and no rule goes into one of its own, which the other uses.

/** Stands before the text of each file of a program that has more than one. */
const FILE = /^\/\/ file (\w+\.slg)\n/m;
export const BASE = "base";

/** The files of a text: the one it is, or those it has behind their names. */
export function filesOf(text: string): [name: string, text: string][] {
  const [first = "", ...rest] = text.split(FILE);
  if (rest.length === 0) return [["m.slg", first]];
  return rest.flatMap((name, i): [string, string][] => (i % 2 === 0 ? [[name, rest[i + 1] ?? ""]] : []));
}

/** What a declaration is called, the variants of a sum and the members of a type. */
export function namesOf(decl: string): string[] {
  const head = /^(?:type|layout|const|fn|event|state|handler|rule|task|test|law) (\w+)/m.exec(decl);
  if (head?.[1] === undefined) return [];
  const sum = /^type \w+ = (.*);$/m.exec(decl)?.[1];
  const variants = sum === undefined || !/\bV\d/.test(sum) ? [] : [...sum.matchAll(/(?:^|\| )(V\d+)/g)].map((m) => m[1] ?? "");
  const members = /^(?:type|layout) /m.test(decl) ? [...decl.matchAll(/^fn (\w+)/gm)].map((m) => m[1] ?? "") : [];
  return [head[1], ...variants, ...members];
}

export const words = (text: string): Set<string> => new Set(text.match(/[A-Za-z]\w*/g) ?? []);

/** Which declarations need no state and no rule. */
export function alone(decls: string[]): boolean[] {
  // An error goes by its bare name, so the one with data stays with the rules.
  const may = decls.map((d) => /^(type|layout|const|fn) (?!Held\()/m.test(d) && !d.startsWith("handler ") && !d.includes("now()"));
  // Whoever names what stays behind stays behind.
  for (let moved = true; moved; ) {
    const behind = new Set(decls.flatMap((d, i) => (may[i] ? [] : namesOf(d))));
    moved = false;
    for (const [i, d] of decls.entries())
      if (may[i] && [...words(d)].some((w) => behind.has(w))) {
        may[i] = false;
        moved = true;
      }
  }
  return may;
}

/** It stands above every declaration. */
export const isUse = (decl: string): boolean => decl.startsWith("use ");

/** A declaration that other modules may name. */
export const open = (decl: string): string => decl.replace(/^(type|layout|const|fn) /gm, "pub $1 ");

/** The declarations as two modules, or as they are when nothing can stand by itself. */
export function parted(decls: string[]): string {
  const may = alone(decls);
  const base = decls.filter((_, i) => may[i]);
  if (base.length === 0) return decls.join("\n");
  const there = new Set(base.flatMap(namesOf));
  // What a pin expects is the text of a value, and that names no module.
  const named = (text: string): string =>
    text.replace(/^pinned\(\) -> .*$|(?<![\w\\."%])([A-Za-z]\w*)\b(?!: )/gm, (all, word?: string) =>
      word !== undefined && there.has(word) ? `${BASE}.${word}` : all,
    );
  const rest = decls.filter((_, i) => !may[i]).map(named);
  const uses = decls.filter(isUse);
  return [`// file ${BASE}.slg`, ...uses, ...base.map(open), "// file m.slg", `use ${BASE};`, ...rest].join("\n");
}
