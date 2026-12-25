// Expressions of a wanted type, from what is in scope.
import type { Rng } from "./rng.ts";
import { list, type Node, render, type Value } from "./tree.ts";
import * as T from "./types.ts";
import { type Field, type Ty, value } from "./types.ts";

/** `first`: what a state begins with. */
export type Var = { name: string; ty: Ty; place?: boolean; first?: string };
/** `emits`: it may cause what others listen to. `of`: the type whose member it is. */
export type Fn = {
  name: string;
  params: Field[];
  result: Ty;
  fails: boolean;
  reads: boolean;
  emits?: boolean;
  of?: string;
  /** It has a contract. */
  asks?: boolean;
};
/** A `fn` that gives a function. */
export type Maker = { name: string; params: Field[]; from: Ty; to: Ty };
/** What the program declares. `types` are those it is about: what a part is made of is chosen among them. */
export type World = {
  types: Ty[];
  consts: Var[];
  fns: Fn[];
  makers: Maker[];
  rules: Fn[];
  /** Rules that write a place they are lent: their first parameter. */
  lent: Fn[];
  /** What a rule tells somebody outside. */
  sends: Fn[];
  events: Fn[];
  states: Var[];
  errors: string[];
  clock: boolean;
};
export type May = { read: boolean; write: boolean; fail: boolean; emit: boolean };
/** A local that is a function. */
export type Call = { name: string; from: Ty; to: Ty };
/** `may`: what the kind of declaration allows. `deep`: how many levels of parts are left. `gives`: what a `return` has. */
export type Scope = { vars: Var[]; calls?: Call[] | undefined; deep: number; may: May; it: boolean; gives?: Ty | undefined };

type Made = { said: boolean; of: Node };
type Choice = [number, () => Made];

/** The function that says a type where nothing else does. */
export const SAYS = "says";
/** A function of the program that calls the one it is given. */
export const LENDS = "lends";

/** `sure`: it takes every value. `whole`: every value of its variant, so an arm for that one behind it would never run. */
type Pattern = { text: string; vars: Var[]; sure: boolean; whole?: boolean };

const ROUND = ["floor", "ceil", "trunc", "away", "half_even", "half_away"];
const said = (...of: Node[]): Made => ({ said: true, of });
const open = (...of: Node[]): Made => ({ said: false, of });
const deeper = (s: Scope, by = 1): Scope => ({ ...s, deep: s.deep - by });
/** What a lambda sees: `it` of the one around it is out of sight. */
const under = (s: Scope, vars: Var[]): Scope => ({
  ...s,
  vars: [...s.vars.filter((v) => !/^it\b/.test(v.name)), ...vars],
  it: false,
  deep: s.deep - 1,
});

export class Exprs {
  private count = 0;

  constructor(
    readonly r: Rng,
    readonly world: World,
  ) {}

  fresh(prefix: string): string {
    this.count += 1;
    return `${prefix}${this.count}`;
  }

  /** A value where its place says the type. */
  val(t: Ty, s: Scope): Value {
    return value(t, this.make(t, s).of);
  }

  /** A value where nothing around it says the type. */
  syn(t: Ty, s: Scope): Value {
    const made = this.make(t, s);
    return value(t, made.said ? made.of : [`${SAYS}[${this.r.chance(0.2) ? t.name : T.bare(t)}](`, value(t, made.of), ")"]);
  }

  private literal(t: Ty): Made {
    const drawn = T.literal(t, this.r, 2);
    // `-1.abs()` is the negative of `1.abs()`.
    const v = /^-/.test(render(drawn)) ? { ...drawn, of: ["(", drawn.of, ")"] } : drawn;
    const plain = ["Bool", "Text", "Time", "Date", "Bytes", "Url", "word", "Int"].includes(t.k) || (t.k === "fixed" && t.unit !== "");
    return { said: plain, of: v.of };
  }

  private make(t: Ty, s: Scope): Made {
    const r = this.r;
    // A value with a claim is one without it too.
    const near = [...s.vars, ...this.world.consts].filter((v) => v.ty.name === t.name || (T.bare(v.ty) === t.name && v.ty.k !== "Map"));
    if (near.length > 0 && r.chance(s.deep <= 0 ? 0.8 : 0.3)) return said(r.one(near).name);
    if (s.deep <= 0) return this.literal(t);
    const own = this.own(t, s);
    const choices: Choice[] = [[2, () => this.literal(t)], ...own, ...this.anywhere(t, s)];
    return r.weighted(choices)();
  }

  /** One of the program's types that fits, else one made here. */
  private like<X extends Ty>(fits: (t: Ty) => t is X, otherwise: () => X): X {
    const some = this.world.types.filter(fits);
    return some.length > 0 && this.r.chance(0.8) ? this.r.one(some) : otherwise();
  }

  any(): Ty {
    return this.r.one(this.world.types);
  }

  private key(): Ty {
    return this.like(
      (t): t is Ty => T.isKey(t),
      () => this.r.one([T.INT, T.TEXT]),
    );
  }

  private ordered(): Ty {
    return this.like(
      (t): t is Ty => T.isOrdered(t),
      () => this.r.one([T.INT, T.TEXT, T.FLOAT]),
    );
  }

  private listed(): T.Of<"List"> {
    return this.like(
      (t): t is T.Of<"List"> => t.k === "List",
      () => T.listOf(this.any()),
    );
  }

  /** A function of `params`, as `it`, `x => ..` or a block. */
  lambda(params: Ty[], result: Ty, s: Scope, core = true): Node {
    const r = this.r;
    const outer = core ? s : { ...s, vars: s.vars.filter((v) => !v.place) };
    const [only] = params;
    if (params.length === 1 && only !== undefined && core && !s.it && r.chance(0.5)) {
      const body = this.val(result, { ...under(outer, [{ name: "it", ty: only }]) });
      if (/\bit\b/.test(render(body))) return body;
    }
    const taken = params.map((ty) => this.parameter(ty));
    const inner = under(
      outer,
      taken.flatMap((p) => p.vars),
    );
    const [first] = taken;
    // `((a, b)) =>` takes one pair, `(a, b) =>` two values.
    const alone = taken.length === 1 && !first?.text.startsWith("(");
    const head = alone ? `${first?.text} => ` : `(${taken.map((p) => p.text).join(", ")}) => `;
    if (r.chance(0.15)) {
      const ty = this.any();
      const y = this.fresh("y");
      const more = { ...inner, vars: [...inner.vars, { name: y, ty }] };
      return [
        head,
        "{ ",
        list("stmt", " ", [`let ${y}: ${ty.name} = `, this.val(ty, inner), "; "]),
        "return ",
        this.val(result, more),
        "; }",
      ];
    }
    return [head, this.val(result, inner)];
  }

  /** What a lambda takes: a name, or a pattern that takes every value of the type. */
  private parameter(ty: Ty): { text: string; vars: Var[] } {
    if ((ty.k === "tuple" || ty.k === "record") && this.r.chance(0.3))
      for (let i = 0; i < 4; i++) {
        const p = this.side(ty, 2);
        if (p.sure && p.text.includes("(")) return p;
      }
    const name = this.fresh("h");
    return { text: name, vars: [{ name, ty }] };
  }

  /** Two values that are not one text: a condition on a value and itself decides nothing, and is refused. */
  private two(a: () => Value, b: () => Value): [Value, Value] {
    const left = a();
    let right = b();
    for (let i = 0; i < 9 && render(right) === render(left); i++) right = b();
    return [left, right];
  }

  call(f: Fn, s: Scope): Node {
    const [first, ...rest] = f.params;
    if (f.of !== undefined && first !== undefined && this.r.chance(0.7)) {
      const name = f.name.slice(f.of.length);
      return [this.syn(first.ty, deeper(s)), `${name}(`, this.args(rest, (p) => this.val(p.ty, deeper(s))), ")"];
    }
    return [`${f.name}(`, this.args(f.params, (p) => this.val(p.ty, deeper(s))), ")"];
  }

  /** Arguments: the first by its place, the others by name in any order, for they run as they are written. */
  args(params: Field[], value: (p: Field) => Node): Node {
    const given = params.filter((p) => p.start === undefined || this.r.chance(0.6)).map((p) => ({ p, v: value(p) }));
    const placed = given[0]?.p === params[0] && this.r.chance(0.85) ? given.splice(0, 1).map(({ v }) => v) : [];
    if (this.r.chance(0.3)) given.reverse();
    const all = [...placed, ...given.map(({ p, v }): Node => [`${p.name}: `, v])];
    return list("", ", ", all, all.length);
  }

  /** What gives any type: a choice, a part of something that holds it, a call. */
  private anywhere(t: Ty, s: Scope): Choice[] {
    const r = this.r;
    const d = deeper(s);
    const other = () => this.val(t, deeper(s, 2));
    const out: Choice[] = [
      [
        2,
        () => {
          const [a, b] = this.two(
            () => this.val(t, d),
            () => this.val(t, d),
          );
          return open("(if ", this.val(T.BOOL, d), " then ", a, " else ", b, ")");
        },
      ],
      [2, () => said("(", this.syn(T.listOf(t), d), "[", this.val(T.INT, d), "] else ", other(), ")")],
      [1, () => said("(", this.syn(T.listOf(t), d), r.one([".first", ".last"]), " else ", other(), ")")],
      [2, () => said("(", this.syn(T.optionOf(t), d), " else ", other(), ")")],
      [
        1,
        () => {
          const k = this.key();
          const m = this.syn(T.mapOf(k, t), d);
          return r.chance(0.5)
            ? said("(", m, "[", this.val(k, d), "] else ", other(), ")")
            : said("(", m, ".get(", this.val(k, d), ") else ", other(), ")");
        },
      ],
      [
        1,
        () => {
          const xs = this.listed();
          return said(this.syn(xs, d), ".fold(", this.syn(t, d), ", ", this.lambda([t, xs.of], t, d), ")");
        },
      ],
      [1, () => said("(", this.syn(T.listOf(t), d), ".find(", this.lambda([t], T.BOOL, d), ") else ", other(), ")")],
    ];
    const fns = this.world.fns.filter((f) => f.result.name === t.name && (s.may.read || !f.reads));
    if (fns.length > 0)
      out.push([
        5,
        () => {
          const f = r.one(fns);
          const call = this.call(f, s);
          return f.fails && (!s.may.fail || r.chance(0.6)) ? said("(", call, " else ", other(), ")") : said(call);
        },
      ]);
    const calls = (s.calls ?? []).filter((c) => c.to.name === t.name);
    if (calls.length > 0)
      out.push([
        9,
        () => {
          const c = r.one(calls);
          return said(`${c.name}(`, this.val(c.from, d), ")");
        },
      ]);
    // Each item goes through it.
    const each = (s.calls ?? []).filter((c) => t.k === "List" && c.to.name === t.of.name);
    if (each.length > 0)
      out.push([
        9,
        () => {
          const c = r.one(each);
          return said(this.syn(T.listOf(c.from), d), ".take(3).map(", s.it ? `z => ${c.name}(z)` : `${c.name}(it)`, ")");
        },
      ]);
    const makers = this.world.makers.filter((m) => m.to.name === t.name);
    if (makers.length > 0)
      out.push([
        5,
        () => {
          const m = r.one(makers);
          return said(
            `${m.name}(`,
            this.args(m.params, (p) => this.val(p.ty, d)),
            ")(",
            this.val(m.from, d),
            ")",
          );
        },
      ]);
    if (s.may.write) {
      const rules = this.world.rules.filter((f) => f.result.name === t.name && (s.may.emit || !f.emits));
      if (rules.length > 0)
        out.push([
          4,
          () => {
            const f = r.one(rules);
            return r.chance(0.5) ? said("(", this.call(f, s), " else ", other(), ")") : said(this.call(f, s));
          },
        ]);
    }
    if (s.may.read) {
      const states = this.world.states.filter((v) => v.ty.name === t.name);
      if (states.length > 0) out.push([4, () => said(r.one(states).name)]);
    }
    const arrays = this.world.types.filter((a): a is T.Of<"Array"> => a.k === "Array" && a.of.name === t.name);
    if (arrays.length > 0)
      out.push([
        3,
        () => {
          const a = r.one(arrays);
          return r.chance(0.7)
            ? said(this.syn(a, d), `[${r.int(0, a.size - 1)}]`)
            : said("(", this.syn(a, d), ".get(", this.val(T.INT, d), ") else ", other(), ")");
        },
      ]);
    const holders = this.world.types.flatMap((h) =>
      h.k === "record" ? h.fields.filter((f) => f.ty.name === t.name).map((f) => ({ h, f })) : [],
    );
    if (holders.length > 0)
      out.push([
        3,
        () => {
          const { h, f } = r.one(holders);
          return said(this.syn(h, d), `.${f.name}`);
        },
      ]);
    if (s.may.write && this.world.clock && t.k === "Time") out.push([6, () => said("now()")]);
    if (s.may.write && this.world.clock && t.k === "Int")
      out.push([2, () => said("random.int(", r.one(["1..=6", "-9..<9", "0..=0", "0..=1000000"]), ")")]);
    out.push([
      1,
      () => {
        const from = this.any();
        return open(`${LENDS}(`, this.syn(from, d), ", ", this.lambda([from], t, d, false), ")");
      },
    ]);
    if (T.isOrdered(t)) out.push([1, () => said("(", this.syn(T.listOf(t), d), r.one([".min()", ".max()"]), " else ", other(), ")")]);
    return out;
  }

  /** What gives this type and no other. */
  private own(t: Ty, s: Scope): Choice[] {
    const r = this.r;
    const d = deeper(s);
    const v = (ty: Ty) => this.val(ty, d);
    const y = (ty: Ty) => this.syn(ty, d);
    const small = (lo: number, hi: number) => value({ k: "range", name: "Int", lo, hi }, String(r.int(lo, hi)));
    const same = () => y(t);
    switch (t.k) {
      case "Bool":
        return this.truths(s);
      case "Int":
        return [
          [6, () => said("(", y(t), r.one([" + ", " - "]), v(t), ")")],
          [2, () => said("(", y(t), " * ", v(t), ")")],
          [1, () => said("(-", y(t), ")")],
          [2, () => said("(", y(t), " mod ", r.chance(0.8) ? small(1, 9) : v(t), ")")],
          [2, () => said(y(t), ".div(", r.chance(0.8) ? small(1, 9) : v(t), `, ${r.one(ROUND)})`)],
          [1, () => said("(", y(t), ".abs()", r.one([" band ", " bor ", " bxor "]), v(t), ".abs())")],
          [1, () => said("(", y(t), ".abs()", r.one([" shl ", " shr "]), small(0, 40), ")")],
          [1, () => said("(", y(t), " ^ ", small(0, 5), ")")],
          [2, () => said(y(t), r.one([".min(", ".max("]), v(t), ")")],
          [1, () => said(y(t), `.clamp(${r.int(-9, 0)}, hi: ${r.int(0, 99)})`)],
          [1, () => said(y(t), ".abs()")],
          [2, () => said(y(this.listed()), ".size")],
          [2, () => said(y(T.TEXT), ".size")],
          [1, () => said(y(T.listOf(t)), ".sum()")],
          [
            2,
            () => {
              const xs = this.listed();
              return said(y(xs), ".sum(", this.lambda([xs.of], t, d), ")");
            },
          ],
          [
            1,
            () => {
              const xs = this.listed();
              return said("(", y(xs), ".position(", this.lambda([xs.of], T.BOOL, d), ") else ", v(t), ")");
            },
          ],
          [1, () => said("(", small(-9, 9), r.one(["..=", "..<"]), small(-9, 99), ").size")],
          [1, () => said(y(this.word()), r.one([".int", ".trailing_zeros()", ".leading_zeros()", ".count_ones()"]))],
          [1, () => said(y(T.TEXT), ".bytes.size")],
          [1, () => said("(", y(T.DATE), " - ", y(T.DATE), ")")],
          [1, () => said(y(T.DATE), r.one([".year", ".month", ".day", ".weekday"]))],
          [1, () => said(y(T.TIME), ".div(", r.one(["1s", "7ns", "1min", "-3s"]), `, ${r.one(ROUND)})`)],
          [1, () => said("(", y(T.FLOAT), `.round(${r.one(ROUND)}) else `, v(t), ")")],
          ...this.ofUrls(() => said("(", y(T.URL), ".port else ", v(t), ")")),
        ];
      case "word":
        return [
          [4, () => said("(", same(), r.one([" + ", " - ", " * "]), v(t), ")")],
          [2, () => said("(", same(), r.one([" band ", " bor ", " bxor "]), v(t), ")")],
          [1, () => said("(", same(), r.one([" shl ", " shr "]), small(0, t.bits - 1), ")")],
          [2, () => said(`${t.name}.wrap(`, v(T.INT), ")")],
          [1, () => said(same(), ".invert()")],
          [1, () => said(same(), `.clamp(${r.int(0, 3)}${t.name}, hi: ${r.int(3, 100)}${t.name})`)],
          [1, () => said(`(${t.name}.of_bytes(`, y(T.BYTES), r.one([", little)", ", big)"]), " else ", v(t), ")")],
          [1, () => said("(", same(), ".div(", v(t), `, ${r.one(ROUND)}) else `, v(t), ")")],
          [1, () => said("(", same(), " mod ", v(t), " else ", v(t), ")")],
          [1, () => said(same(), r.one([".min(", ".max("]), v(t), ")")],
        ];
      case "Float":
        return [
          [4, () => said("(", same(), r.one([" + ", " - ", " * ", " / "]), v(t), ")")],
          [1, () => said(same(), r.one([".sqrt()", ".abs()"]))],
          [1, () => said(y(T.INT), ".float")],
          [1, () => said(same(), r.one([".min(", ".max("]), v(t), ")")],
          [1, () => said(y(T.listOf(t)), ".sum()")],
          [1, () => said("(", y(T.TIME), " / ", y(T.TIME), ")")],
        ];
      case "Decimal":
        return [
          [4, () => said("(", same(), r.one([" + ", " - ", " * "]), v(t), ")")],
          [1, () => said("(", same(), " / ", v(t), " else ", v(t), ")")],
          [1, () => said(y(T.INT), ".decimal")],
          [1, () => said(same(), r.one([".min(", ".max("]), v(t), ")")],
          [1, () => said(same(), ".abs()")],
        ];
      case "fixed":
        return [
          [4, () => said("(", same(), r.one([" + ", " - "]), v(t), ")")],
          [2, () => said("(", same(), " * ", v(T.INT), ")")],
          [1, () => open("(", same(), " * ", T.literal(T.DECIMAL, r), `).round(${r.one(ROUND)})`)],
          [1, () => open("(", same(), " / ", small(1, 9), `).round(${r.one(ROUND)})`)],
          [1, () => said(same(), r.one([".min(", ".max("]), v(t), ")")],
          [1, () => said(same(), ".abs()")],
          [1, () => said(y(T.listOf(t)), ".sum()")],
        ];
      case "Time":
        return [
          [4, () => said("(", same(), r.one([" + ", " - "]), v(t), ")")],
          [1, () => said("(", y(T.INT), " * ", same(), ")")],
          [1, () => said(same(), r.one([".min(", ".max("]), v(t), ")")],
          [1, () => said(same(), ".abs()")],
          [1, () => said(same(), `.clamp(-${r.int(0, 3)}s, hi: ${r.int(0, 9)}min)`)],
        ];
      case "Date":
        return [[3, () => said("(", same(), r.one([" + ", " - "]), small(-400, 40000), ")")]];
      case "Text":
        return this.texts(s);
      case "Bytes":
        return [
          [3, () => said("(", same(), " + ", v(t), ")")],
          [2, () => said(same(), r.one([".take(", ".drop("]), v(T.INT), ")")],

          [2, () => said(y(this.word()), r.one([".to_bytes(little)", ".to_bytes(big)"]))],
          [2, () => said(y(T.TEXT), ".bytes")],
          ...this.world.types.filter(T.isLayout).map((of): Choice => [3, () => said(y(of), ".encode()")]),
        ];
      case "List":
        return this.lists(t, s);
      case "Array":
        return [
          [
            4,
            () =>
              open(
                "[",
                list(
                  "",
                  ", ",
                  Array.from({ length: t.size }, () => v(t.of)),
                  t.size,
                ),
                "]",
              ),
          ],
          [1, () => open("Array(fill: ", v(t.of), ")")],
        ];
      case "Set":
        return [
          [
            2,
            () =>
              open(
                "Set(",
                list(
                  "item",
                  ", ",
                  r.many(0, 3, () => v(t.of)),
                ),
                ")",
              ),
          ],
          [3, () => said("(", same(), r.one([" + ", " - "]), v(t), ")")],
          [2, () => said(same(), ".filter(", this.lambda([t.of], T.BOOL, d), ")")],
          [
            2,
            () => {
              const k = this.key();
              return open(y(T.setOf(k)), ".map(", this.lambda([k], t.of, d), ")");
            },
          ],
        ];
      case "Map":
        return [
          [
            2,
            () =>
              open(
                "Map(",
                list(
                  "entry",
                  ", ",
                  r.many(0, 2, () => [v(t.key), " -> ", v(t.of)]),
                ),
                ")",
              ),
          ],
          ...(t.of.k === "List"
            ? [[4, () => said(y(t.of), ".group_by(", this.lambda([(t.of as T.Of<"List">).of], t.key, d), ")")] satisfies Choice]
            : []),
        ];
      case "Option":
        return [
          [4, () => open("Some(", v(t.of), ")")],
          [2, () => said(y(T.listOf(t.of)), ".get(", v(T.INT), ")")],
          [2, () => said(y(T.listOf(t.of)), ".find(", this.lambda([t.of], T.BOOL, d), ")")],
          [
            2,
            () => {
              const k = this.key();
              return said(y(T.mapOf(k, t.of)), ".get(", v(k), ")");
            },
          ],
        ];
      case "tuple":
        return [
          [
            5,
            () => ({
              said: false,
              of: [
                "(",
                list(
                  "",
                  ", ",
                  t.items.map((i) => v(i)),
                  t.items.length,
                ),
                ")",
              ],
            }),
          ],
        ];
      case "record":
        return [
          [5, () => open(this.built(t.ctor, t.fields, t, d))],
          [
            t.fields.length === 0 ? 0 : 2,
            () => {
              const f = r.one(t.fields);
              return said(same(), `.with(${f.name}: `, v(f.ty), ")");
            },
          ],
          ...(T.isLayout(t) ? [[4, () => said(`(${t.name}.decode(`, this.encoded(t, d), ") else ", v(t), ")")] as Choice] : []),
        ];
      case "sum":
        return [
          [
            5,
            () => {
              const c = r.one(t.variants);
              return open(this.built(c.name, c.fields, t, d));
            },
          ],
        ];
      default:
        return [];
    }
  }

  private word(): T.Of<"word"> {
    return this.like(
      (t): t is T.Of<"word"> => t.k === "word",
      () => T.word(8, false),
    );
  }

  private built(name: string, fields: Field[], whole: Ty, d: Scope): Node {
    if (fields.length === 0) return T.empty(name, whole);
    return [`${name}(`, this.args(fields, (f) => this.val(T.fieldTy(f, whole), d)), ")"];
  }

  private truths(s: Scope): Choice[] {
    const r = this.r;
    const d = deeper(s);
    const b = () => this.val(T.BOOL, d);
    const over = (word: string): Choice => [
      2,
      () => {
        const xs = this.listed();
        return said(this.syn(xs, d), `.${word}(`, this.lambda([xs.of], T.BOOL, d), ")");
      },
    ];
    return [
      [
        5,
        () => {
          const t = this.ordered();
          const [a, c] = this.two(
            () => this.syn(t, d),
            () => this.syn(t, d),
          );
          return said("(", a, r.one([" < ", " <= ", " > ", " >= "]), c, ")");
        },
      ],
      [
        1,
        () => {
          const t = this.ordered();
          const [a, c] = r.one([
            [" < ", " <= "],
            [" <= ", " < "],
            [" >= ", " > "],
            [" == ", " <= "],
          ] as const);
          return said("(", this.syn(t, d), a, this.syn(t, d), c, this.syn(t, d), ")");
        },
      ],
      [
        5,
        () => {
          const t = this.any();
          const [a, c] = this.two(
            () => this.syn(t, d),
            () => this.syn(t, d),
          );
          return said("(", a, r.one([" == ", " != "]), c, ")");
        },
      ],
      [4, () => said("(", b(), r.one([" and ", " or ", " implies "]), b(), ")")],
      [1, () => said("(not ", b(), ")")],
      over("all"),
      over("any"),
      [
        2,
        () => {
          const t = this.any();
          return said("(", this.syn(t, d), " in ", this.syn(T.listOf(t), d), ")");
        },
      ],
      [
        2,
        () => {
          const t = this.key();
          return said("(", this.syn(t, d), " in ", this.syn(r.chance(0.5) ? T.setOf(t) : T.mapOf(t, this.any()), d), ")");
        },
      ],
      [1, () => said(this.syn(T.TEXT, d), r.one([".starts_with(", ".contains("]), this.val(T.TEXT, d), ")")],
      [1, () => said(this.syn(T.TEXT, d), `.matches(re"${T.regex(r)}")`)],
      [2, () => this.matches(s)],
    ];
  }

  /** `x.is(p) and ..`, which reads what `p` binds. */
  private matches(s: Scope): Made {
    const t = this.like(
      (t): t is Ty => ["Option", "sum", "tuple", "record"].includes(t.k),
      () => T.optionOf(T.INT),
    );
    const d = deeper(s);
    const p = this.pattern(t, 2);
    const tail = p.vars.length > 0 && this.r.chance(0.7) ? [" and ", this.val(T.BOOL, { ...d, vars: [...d.vars, ...p.vars] })] : [];
    return said("(", this.syn(t, d), ".is(", p.text, ")", tail, ")");
  }

  private texts(s: Scope): Choice[] {
    const r = this.r;
    const d = deeper(s);
    const t = () => this.syn(T.TEXT, d);
    const v = () => this.val(T.TEXT, d);
    return [
      [
        6,
        () => {
          const holes = r.many(1, 3, (): Node => {
            // A rule that writes a text of its own state quotes the quotes of the last round: it grows without an end.
            const x = this.syn(s.may.write ? r.one([T.INT, T.BOOL, this.word()]) : this.any(), d);
            const plain = !/["{}\\]/.test(render(x));
            // A name in a value stays a word of its own, so that it can be told from the letters around it.
            const [before, after] = [T.letters(r, 1), T.letters(r, 1)];
            return [before, plain ? [/\w$/.test(before) ? " {" : "{", x, /^\w/.test(after) ? "} " : "}"] : "", after];
          });
          return said('"', list("hole", "", holes), '"');
        },
      ],
      [2, () => said(t(), r.one([".take(", ".drop("]), this.val(T.INT, d), ")")],
      [1, () => said(t(), r.one([".trim()", ".lower()"]))],
      [1, () => said(t(), `.replace("${r.one(["a", "ab", "é", "😀", " "])}", new: `, v(), ")")],
      [2, () => said(this.syn(T.listOf(T.TEXT), d), ".join(", v(), ")")],
      [1, () => said("(", this.syn(T.BYTES, d), ".text() else ", v(), ")")],
      ...this.ofUrls(() => said(this.syn(T.URL, d), r.one([".scheme", ".host", ".path"]))),
      ...this.ofUrls(() => said("(", this.syn(T.URL, d), r.one([".query", ".fragment"]), " else ", v(), ")")),
    ];
  }

  /** Bytes that are a value of a layout, nearly one, or of its length. */
  encoded(t: T.Layout, s: Scope): Node {
    const r = this.r;
    const [at, whole] = [r.int(0, Math.max(t.bytes, 1) - 1), (): Node => [this.syn(t, s), ".encode()"]];
    const byte = () => r.one(["\\x00", "\\x01", "\\xff", "\\x80", "\\x11", "a", "\\n"]);
    return r.weighted<() => Node>([
      [2, whole],
      [2, () => [whole(), `.take(${at}) + b"${byte()}" + `, whole(), `.drop(${at + 1})`]],
      [3, () => `b"${Array.from({ length: t.bytes }, byte).join("")}"`],
      [1, () => this.val(T.BYTES, s)],
    ])();
  }

  /** What reads an address, where the program is about them. */
  private ofUrls(made: () => Made): Choice[] {
    return this.world.types.some((t) => t.k === "Url") ? [[2, made]] : [];
  }

  private lists(t: T.Of<"List">, s: Scope): Choice[] {
    const r = this.r;
    const d = deeper(s);
    const same = () => this.syn(t, d);
    const out: Choice[] = [
      [
        3,
        () =>
          open(
            "[",
            list(
              "item",
              ", ",
              r.many(0, 3, () => this.val(t.of, d)),
            ),
            "]",
          ),
      ],
      [2, () => said("(", same(), " + ", this.val(t, d), ")")],
      [
        4,
        () => {
          const xs = this.listed();
          return open(this.syn(xs, d), ".map(", this.lambda([xs.of], t.of, d), ")");
        },
      ],
      [2, () => said(same(), ".filter(", this.lambda([t.of], T.BOOL, d), ")")],
      [
        1,
        () => {
          const xs = this.listed();
          return open(this.syn(xs, d), ".flat_map(", this.lambda([xs.of], t, d), ")");
        },
      ],
      [
        3,
        () => {
          const k = this.key();
          return said(same(), ".sort(", this.lambda([t.of], k, d), r.chance(0.4) ? ", desc: true)" : ")");
        },
      ],
      [1, () => said(same(), r.one([".reversed()", ".distinct()"]))],
      [2, () => said(same(), r.one([".take(", ".drop("]), this.val(T.INT, d), ".abs())")],
      [
        1,
        () =>
          open("(", r.int(-2, 2).toString(), r.one(["..<", "..="]), r.int(-1, 5).toString(), ").map(", this.lambda([T.INT], t.of, d), ")"),
      ],
    ];
    if (T.isKey(t.of)) {
      out.push([1, () => said(this.syn(T.setOf(t.of), d), ".list")]);
      out.push([1, () => said(this.syn(T.mapOf(t.of, this.any()), d), ".keys")]);
      out.push([1, () => said(same(), ".sort()")]);
    }
    out.push([1, () => said(this.syn(T.mapOf(this.key(), t.of), d), ".values")]);
    const entry = this.fresh("h");
    if (T.isKey(t.of)) out.push([1, () => said(this.syn(T.mapOf(t.of, this.any()), d), `.entries.map(${entry} => ${entry}.key)`)]);
    out.push([1, () => said(this.syn(T.mapOf(this.key(), t.of), d), `.entries.reversed().map(${entry} => ${entry}.value)`)]);
    if (t.of.k === "fixed") out.push([2, () => said("(", this.syn(t.of, d), `.split(${r.int(0, 4)}) else `, this.val(t, d), ")")]);
    const arrays = this.world.types.filter((a): a is T.Of<"Array"> => a.k === "Array");
    if (arrays.length > 0) {
      const a = r.one(arrays);
      if (a.of.name === t.of.name) out.push([3, () => said(this.syn(a, d), ".list")]);
      out.push([2, () => open(this.syn(a, d), ".map(", this.lambda([a.of], t.of, d), ")")]);
    }
    if (t.of.k === "Text") out.push([2, () => said(this.syn(T.TEXT, d), `.split("${r.one([",", "a", " ", "ab"])}")`)]);
    if (t.of.name === "u8") out.push([2, () => said(this.syn(T.BYTES, d), ".list")]);
    const pair = t.of;
    if (pair.k === "tuple" && pair.items.length === 2) {
      const [a, b] = pair.items as [Ty, Ty];
      out.push([3, () => said("(", this.syn(T.listOf(a), d), ".zip(", this.val(T.listOf(b), d), ") else ", this.val(t, d), ")")]);
    }
    return out;
  }

  /** A pattern of a value of `t`, now and then of two sides. */
  pattern(t: Ty, deep: number): Pattern {
    const one = this.side(t, deep);
    if (one.sure || one.vars.length > 0 || !this.r.chance(0.15)) return one;
    const two = this.side(t, deep);
    if (two.sure || two.vars.length > 0 || two.text === one.text) return one;
    return { text: `${one.text} | ${two.text}`, vars: [], sure: false, whole: (one.whole ?? false) || (two.whole ?? false) };
  }

  /** A pattern of one side that need not match, and what it binds. */
  private side(t: Ty, deep: number): Pattern {
    const r = this.r;
    const bind = () => {
      const name = this.fresh("p");
      return { text: name, vars: [{ name, ty: t }], sure: true };
    };
    if (deep <= 0 || r.chance(0.25)) return r.chance(0.6) ? bind() : { text: "_", vars: [], sure: true };
    const all = (name: string, parts: { of: Ty; field?: string }[]) => {
      const ps = parts.map((p) => ({ ...this.pattern(p.of, deep - 1), field: p.field }));
      const text = ps.map((p, i) => (i > 0 && p.field !== undefined && r.chance(0.5) ? `${p.field}: ${p.text}` : p.text));
      // What stands behind a named field is named too.
      const from = text.findIndex((x) => x.includes(": "));
      const shown = ps.map((p, i) => (from >= 0 && i >= from && p.field !== undefined ? `${p.field}: ${p.text}` : p.text));
      return {
        text: parts.length === 0 ? T.empty(name, t) : `${name}(${shown.join(", ")})`,
        vars: ps.flatMap((p) => p.vars),
        sure: ps.every((p) => p.sure),
      };
    };
    const part = (p: { text: string; vars: Var[]; sure: boolean }) => ({ ...p, sure: false, whole: p.sure });
    const fields = (fs: Field[]) => fs.map((f) => ({ of: T.fieldTy(f, t), field: f.name }));
    switch (t.k) {
      case "Option":
        return r.chance(0.3) ? { text: "none", vars: [], sure: false, whole: true } : part(all("Some", [{ of: t.of }]));
      case "tuple":
        return all(
          "",
          t.items.map((of) => ({ of })),
        );
      case "record":
        return all(t.ctor, fields(t.fields));
      case "sum": {
        const c = r.one(t.variants);
        return part(all(c.name, fields(c.fields)));
      }
      case "Int":
        return r.chance(0.4)
          ? { text: `${r.int(-5, 0)}..=${r.int(1, 20)}`, vars: [], sure: false }
          : { text: String(r.int(-3, 9)), vars: [], sure: false };
      case "range":
        return { text: String(r.int(t.lo, t.hi)), vars: [], sure: t.lo === t.hi };
      case "Bool":
      case "Text":
      case "Time":
      case "Date":
      case "word":
        return { text: render(T.literal(t, r, 0)), vars: [], sure: false };
      default:
        return bind();
    }
  }

  /** `match x { .. }` that gives a `t`: narrow arms first, then one for whatever is left. */
  match(t: Ty, s: Scope, arm: (more: Var[]) => Node): Node {
    const from = this.like(
      (t): t is Ty => ["Option", "sum", "tuple", "record", "range", "Int", "Text"].includes(t.k),
      () => T.optionOf(t),
    );
    const d = deeper(s);
    const narrow = this.r.many(0, 2, () => this.pattern(from, 2)).filter((p) => !p.sure && !p.whole);
    const seen = new Set<string>();
    const arms = narrow
      .filter((p) => !seen.has(p.text) && seen.add(p.text) !== undefined)
      .map((p): Node => [`${p.text} => `, arm(p.vars), "\n"]);
    const rest = this.rest(from).map((p): Node => [`${p.text} => `, arm(p.vars), "\n"]);
    return ["match ", this.syn(from, d), " {\n", list("arm", "", [...arms, ...rest], 1), "}"];
  }

  private rest(t: Ty): { text: string; vars: Var[] }[] {
    if (t.k === "sum" && this.r.chance(0.6))
      return t.variants.map((c) => {
        const vars = c.fields.map((f) => ({ name: this.fresh("p"), ty: T.fieldTy(f, t) }));
        return { text: vars.length === 0 ? c.name : `${c.name}(${vars.map((v) => v.name).join(", ")})`, vars };
      });
    if (this.r.chance(0.5)) return [{ text: "_", vars: [] }];
    const name = this.fresh("p");
    return [{ text: name, vars: [{ name, ty: t }] }];
  }
}
