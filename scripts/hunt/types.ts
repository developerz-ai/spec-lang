// The types that a generated program uses, and values of them written out.
import type { Rng } from "./rng.ts";
import { list, type Node, render, type Value } from "./tree.ts";

/** `start`: its default, when it has one. `label`: who may see it. */
export type Field = { name: string; ty: Ty; start?: Node; label?: string };
export type Variant = { name: string; fields: Field[] };
export type Ty = { name: string } & (
  | { k: "Bool" | "Int" | "Text" | "Float" | "Decimal" | "Time" | "Date" | "Bytes" | "Url" }
  | { k: "range"; lo: number; hi: number }
  | { k: "word"; bits: number; signed: boolean }
  /** `some`: constants that are one. Only a test and a constant may write an id out. */
  | { k: "Id"; some: string[] }
  | { k: "fixed"; digits: number; unit: string }
  | { k: "List"; of: Ty }
  | { k: "Array"; of: Ty; size: number }
  | { k: "Set"; of: Ty }
  | { k: "Option"; of: Ty }
  | { k: "Map"; key: Ty; of: Ty }
  | { k: "tuple"; items: Ty[] }
  /** `bytes`: how many a layout takes. */
  | { k: "record"; ctor: string; fields: Field[]; bytes?: number }
  /** `fields` of a variant may name the sum itself: `self` stands for it. */
  | { k: "sum"; variants: Variant[] }
  /** A type with a claim; `some` are values that it holds of. */
  | { k: "claim"; of: Ty; some: string[] }
  | { k: "self" }
);
export type Kind = Ty["k"];
export type Of<K extends Kind> = Ty & { k: K };

const plain = (k: "Bool" | "Int" | "Text" | "Float" | "Decimal" | "Time" | "Date" | "Bytes" | "Url"): Ty => ({ k, name: k });
export const BOOL = plain("Bool");
export const INT = plain("Int");
export const TEXT = plain("Text");
export const FLOAT = plain("Float");
export const DECIMAL = plain("Decimal");
export const TIME = plain("Time");
export const DATE = plain("Date");
export const BYTES = plain("Bytes");
export const URL = plain("Url");
/** What a rule or a task gives that gives nothing. */
export const UNIT: Ty = { k: "tuple", name: "()", items: [] };
export const word = (bits: number, signed: boolean): Of<"word"> => ({ k: "word", name: `${signed ? "i" : "u"}${bits}`, bits, signed });
export const decimal = (digits: number): Of<"fixed"> => ({ k: "fixed", name: `Decimal[${digits}]`, digits, unit: "" });
export const USD: Of<"fixed"> = { k: "fixed", name: "Money[USD]", digits: 2, unit: "USD" };
export const idOf = (of: string, some: string[]): Of<"Id"> => ({ k: "Id", name: `Id[${of}]`, some });
export const listOf = (of: Ty): Of<"List"> => ({ k: "List", name: `List[${of.name}]`, of });
export const arrayOf = (of: Ty, size: number): Of<"Array"> => ({ k: "Array", name: `Array[${of.name}, ${size}]`, of, size });
export const rangeOf = (lo: number, hi: number): Of<"range"> => ({ k: "range", name: `${lo}..=${hi}`, lo, hi });
/** So many bytes. */
export const bytesOf = (size: number): Of<"claim"> => {
  const some = ["\\x00", "\\xff", "a", "\\x80"].map((b) => `b"${b.repeat(size)}"`);
  return { k: "claim", name: `Bytes[${size}]`, of: BYTES, some };
};
export const setOf = (of: Ty): Of<"Set"> => ({ k: "Set", name: `Set[${of.name}]`, of });
export const optionOf = (of: Ty): Of<"Option"> => ({ k: "Option", name: `Option[${of.name}]`, of });
export const mapOf = (key: Ty, of: Ty): Of<"Map"> => ({ k: "Map", name: `Map[${key.name}, ${of.name}]`, key, of });
export const tupleOf = (items: Ty[]): Of<"tuple"> => ({ k: "tuple", name: `(${items.map((t) => t.name).join(", ")})`, items });

/** The types that a value of `t` holds one of, right inside it. */
export function inside(t: Ty): Ty[] {
  switch (t.k) {
    case "List":
    case "Array":
    case "Set":
    case "Option":
    case "claim":
      return [t.of];
    case "Map":
      return [t.key, t.of];
    case "tuple":
      return t.items;
    case "record":
      return t.fields.map((f) => f.ty);
    case "sum":
      return t.variants.flatMap((v) => v.fields.map((f) => f.ty));
    default:
      return [];
  }
}

/** The name of a type without its claims: no backend takes a type argument that has one. */
export function bare(t: Ty): string {
  switch (t.k) {
    case "range":
      return "Int";
    case "claim":
      return bare(t.of);
    case "List":
    case "Set":
    case "Option":
      return `${t.k}[${bare(t.of)}]`;
    case "Array":
      return `Array[${bare(t.of)}, ${t.size}]`;
    case "Map":
      return `Map[${bare(t.key)}, ${bare(t.of)}]`;
    case "tuple":
      return `(${t.items.map(bare).join(", ")})`;
    default:
      return t.name;
  }
}

/** Whether a value can be a key of a `Map`, or an item of a `Set`: a `Float` cannot. */
export const isKey = (t: Ty): boolean => t.k !== "Float" && inside(t).every((x) => x.k === "self" || isKey(x));

/** `<` is written between these. */
export const isOrdered = (t: Ty): boolean =>
  ["Int", "Text", "Float", "Decimal", "Time", "Date", "Bytes", "range", "word", "fixed"].includes(t.k);

/** Whether the type says how much room a value takes: no text and no collection in it. */
export const isSmall = (t: Ty): boolean =>
  !["Text", "Bytes", "Url", "List", "Set", "Map", "self"].includes(t.k) && inside(t).every(isSmall);

export type Layout = Of<"record"> & { bytes: number };
export const isLayout = (t: Ty): t is Layout => t.k === "record" && t.bytes !== undefined;

export const fieldTy = (f: Field, whole: Ty): Ty => (f.ty.k === "self" ? whole : f.ty);

export const value = (t: Ty, of: Node): Value => ({ ty: t.name, least: least(t), of });

/** The arguments of a constructor: the first by its place, the others by name. */
export const args = (fields: { name: string }[], values: Node[]): Node =>
  list(
    "",
    ", ",
    values.map((v, i) => (i === 0 ? v : [`${fields[i]?.name}: `, v])),
    values.length,
  );

/** One that has nothing in it: of a sum it is a variant's name alone. */
export const empty = (name: string, whole: Ty): string => (whole.k === "record" ? `${name}()` : name);

const built = (name: string, fields: Field[], whole: Ty): string =>
  fields.length === 0
    ? empty(name, whole)
    : `${name}(${fields.map((f, i) => (i === 0 ? least(fieldTy(f, whole)) : `${f.name}: ${least(fieldTy(f, whole))}`)).join(", ")})`;

/** The smallest text of a value. */
export function least(t: Ty): string {
  switch (t.k) {
    case "Bool":
      return "false";
    case "Text":
      return '""';
    case "Bytes":
      return 'b""';
    case "Float":
    case "Decimal":
      return "0.0";
    case "Time":
      return "0s";
    case "Date":
      return 'date"2026-01-01"';
    case "Url":
      return 'url"http://a.b/"';
    case "Id":
      return t.some[0] ?? "";
    case "range":
      return String(Math.max(t.lo, Math.min(t.hi, 0)));
    case "fixed":
      return `0${t.unit}`;
    case "List":
      return "[]";
    case "Array":
      return `[${Array(t.size).fill(least(t.of)).join(", ")}]`;
    case "claim":
      return t.some[0] ?? "";
    case "Set":
      return "Set()";
    case "Map":
      return "Map()";
    case "Option":
      return "none";
    case "tuple":
      return `(${t.items.map(least).join(", ")})`;
    case "record":
      return built(t.ctor, t.fields, t);
    case "sum": {
      const v = t.variants.find((v) => v.fields.every((f) => f.ty.k !== "self"));
      return v === undefined ? "" : built(v.name, v.fields, t);
    }
    default:
      return "0";
  }
}

const LETTERS = [
  "a",
  "b",
  "z",
  "A",
  "Z",
  "0",
  " ",
  ",",
  "-",
  "_",
  "é",
  "e\u0301",
  "ß",
  "İ",
  "ı",
  "Σ",
  "ς",
  "ﬀ",
  "ñ",
  "中",
  "\u00a0",
  "\u2003",
];
const RARE = [
  "😀",
  "👩\u200d👧",
  "𝒳",
  "𐐀",
  "\\n",
  "\\t",
  '\\"',
  "\\\\",
  "\\{",
  "\\u{0}",
  "\\u{1F1EA}",
  "\\u{FEFF}",
  "\\u{2028}",
  "\\u{7f}",
  "'",
  "`",
  "$",
  "#",
  "%",
  "?",
  "}",
];

/** The inside of a text literal. */
export const letters = (r: Rng, most: number): string =>
  r.many(0, most, () => (r.chance(0.6) ? r.one(["a", "b", "ab", "x"]) : r.chance(0.7) ? r.one(LETTERS) : r.one(RARE))).join("");

/** The inside of a pattern of texts. */
export function regex(r: Rng, deep = 2): string {
  const atom = (): string =>
    r.weighted<() => string>([
      [4, () => r.one(["a", "b", "x", "é", "😀", " "])],
      [3, () => r.one(["[a-c]", "[^a]", ".", "\\d", "\\s", "\\w", "[é-ñ]", "[^\\w ]", "\\."])],
      [deep > 0 ? 2 : 0, () => `(${regex(r, deep - 1)}|${regex(r, deep - 1)})`],
    ])();
  return r.many(1, 3, () => atom() + r.one(["", "", "", "*", "+", "?", "{2}", "{1,3}", "{0,}"])).join("");
}

const EDGES = [31, 32, 53, 63, 64, 126];
function whole(r: Rng): string {
  if (r.chance(0.85)) return String(r.int(-9, 20));
  if (r.chance(0.5)) return String(r.int(-100000, 100000));
  const edge = 2n ** BigInt(r.one(EDGES)) + BigInt(r.int(-1, 1));
  return String(r.chance(0.5) ? edge : -edge);
}

function float(r: Rng): string {
  const n = r.weighted([
    [6, () => `${r.int(-20, 20)}.${r.one(["0", "5", "25", "1", "3", "75"])}`],
    [1, () => r.one(["1e308", "1.5e-9", "1e21", "0.000001", "1e-7", "9007199254740993.0", "-0.0", "4.9e-324", "123456789012345680.0"])],
  ])();
  return n;
}

const digits = (r: Rng, n: number, most: number): string => {
  const whole = r.chance(0.9) ? r.int(-most, most) : r.int(-1e9, 1e9);
  const rest = n === 0 ? "" : `.${Array.from({ length: n }, () => r.int(0, 9)).join("")}`;
  return `${whole}${rest}`;
};

/** How many parts a collection has at most. */
const nulls = (d: number): number => (d <= 0 ? 0 : 3);

const first = (n: Node): Node => (Array.isArray(n) ? (n[0] ?? "") : n);

/** A value written out: `deep` levels of what holds others. */
export function literal(t: Ty, r: Rng, deep = 2): Value {
  /** Parts of a collection whose texts differ: an entry that is there twice is refused. */
  const some = (make: () => Node, most = nulls(deep)): Node[] => {
    const all = new Map<string, Node>();
    for (const part of r.many(0, most, make)) all.set(render(first(part)), part);
    return [...all.values()];
  };
  const made = (name: string, fields: Field[]): Node =>
    fields.length === 0
      ? empty(name, t)
      : [
          `${name}(`,
          args(
            fields,
            fields.map((f) => literal(fieldTy(f, t), r, deep - 1)),
          ),
          ")",
        ];
  const text = (): Node => {
    switch (t.k) {
      case "Bool":
        return r.one(["true", "false"]);
      case "Int":
        return whole(r);
      case "range":
        return String(r.chance(0.3) ? r.one([t.lo, t.hi]) : r.int(t.lo, t.hi));
      case "Id":
        return r.one(t.some);
      case "word": {
        const top = 2n ** BigInt(t.bits - (t.signed ? 1 : 0));
        const n = r.one([0n, 1n, 2n, 3n, 7n, top - 1n, top - 2n, top / 2n, ...(t.signed ? [-1n, -top, -top / 2n] : [])]);
        return n === -top ? `${t.name}(${n})` : `${n}${t.name}`;
      }
      case "Float":
        return float(r);
      case "Decimal":
        return digits(r, r.int(1, 4), 30);
      case "fixed":
        return `${digits(r, t.digits, 100)}${t.unit}`;
      case "Text":
        return `"${letters(r, 4)}"`;
      case "Bytes":
        return `b"${r.many(0, 4, () => r.one(["a", "b", "\\x00", "\\xff", "\\x80", "\\n", "\\\\", '\\"', "{", "\\xc3\\xa9", "~"])).join("")}"`;
      case "Time":
        return `${r.int(-3, 100)}${r.one(["ns", "us", "ms", "s", "min", "h", "d"])}`;
      case "Url":
        return `url"${r.one(["http", "https"])}://${r.one(["a.b", "a.example", "127.0.0.1", "[::1]"])}${r.one(["", ":8080", ":81"])}/${r.one(["", "x", "x/%20y", "a;b=c"])}${r.one(["", "?", "?q=1&r=%C3%A9"])}${r.one(["", "", "#f"])}"`;
      case "Date":
        return `date"${r.one(["2026-12-23", "2024-02-29", "2000-01-01", "1999-12-31", "1900-02-28", "2100-03-01", "1582-10-15", "0400-12-31"])}"`;
      case "List":
        return [
          "[",
          list(
            "item",
            ", ",
            some(() => literal(t.of, r, deep - 1)),
          ),
          "]",
        ];
      case "Array":
        return [
          "[",
          list(
            "",
            ", ",
            Array.from({ length: t.size }, () => literal(t.of, r, deep - 1)),
            t.size,
          ),
          "]",
        ];
      case "Set":
        return [
          "Set(",
          list(
            "item",
            ", ",
            some(() => literal(t.of, r, deep - 1)),
          ),
          ")",
        ];
      case "Map":
        return [
          "Map(",
          list(
            "entry",
            ", ",
            some(() => [literal(t.key, r, deep - 1), " -> ", literal(t.of, r, deep - 1)]),
          ),
          ")",
        ];
      case "Option":
        return r.chance(0.3) ? "none" : ["Some(", literal(t.of, r, deep - 1), ")"];
      case "tuple":
        return [
          "(",
          list(
            "",
            ", ",
            t.items.map((i) => literal(i, r, deep - 1)),
            t.items.length,
          ),
          ")",
        ];
      case "record":
        return made(t.ctor, t.fields);
      case "sum": {
        const flat = t.variants.filter((v) => v.fields.every((f) => f.ty.k !== "self"));
        const v = r.one(deep > 0 ? t.variants : flat);
        return made(v.name, v.fields);
      }
      case "claim":
        return r.one(t.some);
      case "self":
        throw new Error("a sum inside itself has the type of the whole");
    }
  };
  return value(t, text());
}
