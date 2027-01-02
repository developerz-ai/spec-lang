// A whole program from a seed: types, states, functions and rules made of drawn expressions and statements, what calls
// rules by itself, and checks that keep what each gives in the world, where the digest of a check has it.
import { Body } from "./body.ts";
import { Exprs, type Fn, LENDS, type May, SAYS, type Scope, type Var, type World } from "./expr.ts";
import { HEAD } from "./mend.ts";
import { Rng } from "./rng.ts";
import { guarded, type Kit, type Known, tenants } from "./rows.ts";
import { list, type Node, render } from "./tree.ts";
import type { Ty } from "./types.ts";
import * as T from "./types.ts";

/** How the test is called that makes the one call which breaks a claim, behind the name of its law or rule. */
export const MET = "_met";

const LOG = "told";
const ALL: May = { read: true, write: true, fail: true, emit: true };
const NONE: May = { read: false, write: false, fail: false, emit: false };

/** The type of a function: `(A -> B)`. */
const arrow = (from: Ty, to: Ty): string => `(${from.k === "tuple" ? `(${from.name})` : from.name} -> ${to.name})`;

const written = (params: T.Field[]): Node[] =>
  params.map(
    (p, i): Node => [i === 0 ? "" : ", ", p.label ?? "", `${p.name}: ${p.ty.name}`, p.start === undefined ? "" : [" = ", p.start]],
  );

/** Nothing but names and types: the grammar has no more for what a variant holds. */
const unlabelled = (fields: T.Field[]): T.Field[] => fields.map(({ name, ty }) => ({ name, ty }));

class Program {
  private readonly x: Exprs;
  private readonly body: Body;
  private readonly world: World;
  private readonly decls: Node[] = [];
  /** The tests without parameters so far: another may begin where one ends. */
  private readonly told: string[] = [];
  private readonly timers: Fn[] = [];
  private readonly tasks: Fn[] = [];
  /** The pretend for what is outside, what it was told, and the rule that keeps that. */
  private outside: { pretend: string; heard: string; keep: string } | undefined;
  /** Whether it is about people: then some values have a label, and what is told has it too. */
  private readonly isPersonal: boolean;
  /** Whether others may call some of it: then each of these says what it uses and how it fails. */
  private readonly isPublic: boolean;
  /** The records that may have members, each with the end of its declaration. */
  private readonly open: { ty: T.Of<"record">; end: Node[] }[] = [];

  constructor(private readonly r: Rng) {
    this.world = {
      types: [],
      consts: [],
      fns: [],
      makers: [],
      rules: [],
      lent: [],
      sends: [],
      events: [],
      states: [],
      errors: ["Odd", "Late", "Gone"],
      clock: r.chance(0.3),
    };
    this.isPersonal = r.chance(0.12);
    this.isPublic = r.chance(0.2);
    this.x = new Exprs(r, this.world);
    this.body = new Body(r, this.x);
  }

  make(): Node {
    const { r, world } = this;
    this.types();
    this.decl("type Held(by: Int);");
    this.decl(`fn ${SAYS}[T](x: T) -> T = x;`);
    this.decl(`fn ${LENDS}[A, B](x: A, f: A -> B) -> B = f(x);`);
    this.decl(this.isPersonal ? "@pii\n" : "", `state ${LOG}: List[Text];`);
    for (let i = r.int(0, 2); i > 0; i--) this.constant();
    for (const { ty, end } of this.open) if (r.chance(0.2)) this.members(ty, end);
    for (let i = r.int(1, 3); i > 0; i--) this.state();
    const layouts = world.types.filter(T.isLayout);
    if (layouts.length > 0 && r.chance(0.6)) this.state(r.one(layouts));
    if (r.chance(0.2)) this.maker();
    if (r.chance(0.35)) this.keepers();
    for (const ty of layouts) this.stored(ty);
    if (layouts.length > 0 && r.chance(0.6)) this.sized();
    if (r.chance(0.25)) this.handler();
    for (let i = r.int(3, 6); i > 0; i--) this.fn();
    if (r.chance(0.4)) this.descent();
    // Rows of somebody come before all that may use them.
    const kit: Kit = { r, x: this.x, body: this.body, decl: (...of) => this.decl(...of), head: () => this.head() };
    if (r.chance(0.15)) {
      // Hardly a place may have what is made of a tenant's row, so a program that hands them round loses most of itself.
      const rows = tenants(kit);
      if (r.chance(0.3)) this.knows(rows);
    }
    if (r.chance(0.2)) this.knows(guarded(kit, MET));
    // What listens is made first, so that it emits nothing itself and nobody is called for ever.
    if (r.chance(0.4)) for (let i = r.int(1, 2); i > 0; i--) this.event();
    if (r.chance(0.35)) for (let i = r.int(1, 2); i > 0; i--) this.lent();
    if (r.chance(0.12)) this.cell();
    if (r.chance(0.06)) this.foreign();
    for (let i = r.int(1, 4); i > 0; i--) this.rule();
    this.flow();
    const every = ["7s", "7s", "14s", "21s", "1min"];
    if (world.clock) for (let i = r.int(1, 3); i > 0; i--) this.timers.push(this.ruled(`@on(every(${r.one(every)}))\n`, [], ALL));
    if (r.chance(0.3)) for (let i = r.int(1, 3); i > 0; i--) this.task();
    if (r.chance(0.6)) this.rarely();
    for (const f of world.fns) this.probe(f, false);
    for (const f of world.rules) this.probe(f, true);
    for (let i = r.int(1, 3); i > 0; i--) this.story();
    for (let i = r.int(1, 3); i > 0; i--) this.law();
    return list("decl", "\n", this.decls);
  }

  private knows({ types, states, fns, rules }: Known): void {
    this.world.types.push(...types);
    this.world.states.push(...states);
    this.world.fns.push(...fns);
    this.world.rules.push(...rules);
  }

  /** Now and then the label of a value about somebody. */
  private label(): { label?: string } {
    return this.isPersonal && this.r.chance(0.3) ? { label: "@pii " } : {};
  }

  private decl(...of: Node[]): void {
    this.decls.push(of);
  }

  /** What stands right before `fn` or `rule`: `pub` now and then, and the checker says what it owes (mend.ts). */
  private head(...notes: string[]): Node {
    const items = [...notes, ...(this.isPublic && this.r.chance(0.5) ? ["pub "] : [])];
    // A part of its own each, for one of them may be what the checker points at.
    return list(
      HEAD,
      "",
      items.map((x) => [x]),
    );
  }

  /** The types the program is about. A type that some printer lacks is in few programs, or no program would be printed. */
  private types(): void {
    const { r } = this;
    const all: Ty[] = [T.BOOL, T.INT, T.TEXT];
    if (r.chance(0.15)) {
      this.decl("use storage.layout;");
      const made: T.Of<"record">[] = [];
      for (let i = r.int(1, 2); i > 0; i--) made.push(this.layout(made));
      all.push(...made);
    }
    if (r.chance(0.4)) all.push(T.word(r.one([8, 16, 32, 64]), r.chance(0.5)));
    if (r.chance(0.3)) all.push(T.FLOAT);
    if (r.chance(0.3)) all.push(r.one([T.DECIMAL, T.decimal(2), T.USD]));
    if (this.world.clock || r.chance(0.2)) all.push(T.TIME);
    if (r.chance(0.15)) all.push(T.DATE);
    if (r.chance(0.2)) all.push(T.BYTES);
    if (r.chance(0.12)) all.push(T.URL);
    if (r.chance(0.15)) all.push(this.ids());
    for (let i = r.int(4, 8); i > 0; i--) {
      const made = this.type(all);
      if (!all.some((t) => t.name === made.name)) all.push(made);
    }
    this.world.types.push(...all);
  }

  /** A type made of others. */
  private type(all: Ty[]): Ty {
    const { r, x } = this;
    const any = () => r.one(all);
    const key = () => r.one(all.filter(T.isKey));
    const fields = (lo: number, hi: number) => r.many(lo, hi, (): T.Field => ({ name: x.fresh("c"), ty: any(), ...this.label() }));
    const starts = (fs: T.Field[]) => fs.map((f, i) => (i > 0 && r.chance(0.3) ? { ...f, start: T.literal(f.ty, r, 1) } : f));
    const shown = (fs: T.Field[]): Node[] => written(fs);
    const range = (): Ty => {
      const [name, lo, hi] = [x.fresh("R"), r.int(-3, 1), r.int(3, 12)];
      this.decl(`type ${name} = ${lo}..=${hi};`);
      return { k: "range", name, lo, hi };
    };
    const claim = (): Ty => {
      const name = x.fresh("C");
      const [of, says, some] = r.one<[Ty, string, string[]]>([
        [T.TEXT, "Text[0..=3]", ['""', '"a"', '"ab"', '"é😀"', '" b "']],
        [T.TEXT, 'Text where self.matches(re"[ab]{1,3}|x+")', ['"a"', '"ab"', '"xxxx"']],
        [T.TEXT, 'Text[0..=4] where not self.matches(re"a.*|.*😀")', ['""', '"ba"', '"😀b"']],
        [T.BYTES, "Bytes[0..=2]", ['b""', 'b"a"', 'b"\\x00\\xff"']],
        [T.TEXT, "Text where self.size > 0 and self == self.trim()", ['"a"', '"ab"', '"é"', '"a b"']],
        [T.INT, "Int where self mod 2 == 0", ["0", "2", "(-4)", "100", "18446744073709551616"]],
        [T.INT, "Int where self != 0", ["1", "(-1)", "7", "(-300)"]],
        [T.listOf(T.INT), "List[Int] where self.size <= 2 and self == self.sort()", ["[]", "[1]", "[-1, 4]", "[2, 2]"]],
      ]);
      this.decl(`type ${name} = ${says};`);
      return { k: "claim", name, of, some };
    };
    const record = (): Ty => {
      const name = x.fresh("P");
      const t: T.Of<"record"> = { k: "record", name, ctor: name, fields: r.chance(0.1) ? [] : starts(fields(1, 3)) };
      const end: Node[] = [";"];
      this.decl(`type ${name}(`, shown(t.fields), ")", end);
      this.open.push({ ty: t, end });
      return t;
    };
    const sum = (): Ty => {
      const name = x.fresh("S");
      const variants = r.many(2, 4, () => ({ name: x.fresh("V"), fields: r.chance(0.4) ? [] : unlabelled(fields(1, 2)) }));
      const last = variants.at(-1);
      if (last !== undefined && r.chance(0.3)) last.fields.push({ name: x.fresh("c"), ty: { k: "self", name } });
      const said = variants.map((v, i): Node => [i === 0 ? "" : " | ", v.name, v.fields.length === 0 ? "" : ["(", shown(v.fields), ")"]]);
      this.decl(`type ${name} = `, said, ";");
      return { k: "sum", name, variants };
    };
    const generic = (): Ty => {
      const [name, a, b, of] = [x.fresh("G"), x.fresh("c"), x.fresh("c"), any()];
      this.decl(`type ${name}[T](${a}: T, ${b}: List[T]);`);
      const fields = [
        { name: a, ty: of },
        { name: b, ty: T.listOf(of) },
      ];
      return { k: "record", name: `${name}[${of.name}]`, ctor: name, fields };
    };
    return r.weighted<() => Ty>([
      [2, range],
      [1, claim],
      [3, record],
      [3, sum],
      [1, generic],
      [3, () => T.listOf(any())],
      [2, () => T.optionOf(any())],
      [1, () => T.setOf(key())],
      [2, () => T.mapOf(key(), any())],
      [r.chance(0.3) ? 1 : 0, () => T.arrayOf(any(), r.int(1, 3))],
      [1, () => T.tupleOf([any(), any()])],
    ])();
  }

  /** A type whose values stand in memory: bits that fill whole bytes, words, and room that nobody reads. */
  private layout(others: T.Of<"record">[]): T.Of<"record"> {
    const { r, x } = this;
    const [name, fields, said] = [x.fresh("L"), [] as T.Field[], [] as string[]];
    let at = 0;
    const put = (ty: Ty, bytes: number, as = ty.name): void => {
      const [field, gap] = [x.fresh("c"), r.chance(0.1) ? r.int(1, 3) : 0];
      if (gap > 0) said.push(`_: Bytes[${gap}]`);
      said.push(`${gap > 0 ? `@at(${at + gap}) ` : ""}${field}: ${as}`);
      fields.push({ name: field, ty });
      at += gap + bytes;
    };
    const bits = (): void => {
      const bytes = r.one([1, 2, 4]);
      for (let left = bytes * 8; left > 0; ) {
        const n = r.chance(0.3) ? left : r.int(1, Math.min(left, 12));
        left -= n;
        const field = x.fresh("c");
        if (r.chance(0.2)) said.push(`_: Bits[${n}]`);
        else if (n === 1 && r.chance(0.7)) {
          said.push(`${field}: Bit`);
          fields.push({ name: field, ty: T.BOOL });
        } else {
          said.push(`${field}: Bits[${n}]`);
          fields.push({ name: field, ty: T.rangeOf(0, 2 ** n - 1) });
        }
      }
      at += bytes;
    };
    const word = () => T.word(r.one([8, 16, 32, 64]), r.chance(0.5));
    const claimed = (): void => {
      const ty: Ty = { k: "claim", name: x.fresh("C"), of: T.word(16, false), some: ["1u16", "6u16", "65280u16"] };
      this.decl(`type ${ty.name} = u16 where self in [1, 6, 0xff00];`);
      put(ty, 2);
    };
    const words = (): void => {
      const [of, n] = [word(), r.int(1, 3)];
      put(T.arrayOf(of, n), (n * of.bits) / 8);
    };
    // One in ten has no part at all.
    const parts = r.chance(0.1) ? 0 : r.int(2, 5);
    if (parts > 0) put(T.word(8, false), 1);
    for (let i = 1; i < parts; i++)
      r.weighted<() => void>([
        [4, bits],
        [
          4,
          () => {
            const ty = word();
            put(ty, ty.bits / 8);
          },
        ],
        [1, () => put(T.BOOL, 1)],
        [1, claimed],
        [1, words],
        [
          2,
          () => {
            const n = r.int(1, 3);
            put(T.bytesOf(n), n);
          },
        ],
        [
          others.length > 0 ? 2 : 0,
          () => {
            const ty = r.one(others);
            put(ty, ty.bytes ?? 0);
          },
        ],
      ])();
    const [order, size] = [r.one(["", "@endian(big)\n", "@endian(little)\n"]), r.chance(0.3) ? `@size(${at}B)\n` : ""];
    const end: Node[] = [";"];
    this.decl(`${size}${order}layout ${name}(${said.join(", ")})`, end);
    const ty: T.Of<"record"> = { k: "record", name, ctor: name, fields, bytes: at };
    this.open.push({ ty, end });
    return ty;
  }

  /** A type of ids, with a constant for each that the program writes. */
  private ids(): Ty {
    const some = ["0", "1", "2", "9223372036854775808"].map((n) => {
      const name = this.x.fresh("a");
      this.decl(`const ${name}: Id[User] = Id(${n});`);
      return name;
    });
    return T.idOf("User", some);
  }

  /** A name for a value that is worked out once. */
  private constant(): void {
    const { r, x } = this;
    const [name, ty] = [x.fresh("a"), x.any()];
    this.decl(
      `const ${name}: ${ty.name} = `,
      r.chance(0.5) ? T.literal(ty, r) : x.val(ty, { vars: [], deep: 2, may: NONE, it: false }),
      ";",
    );
    this.world.consts.push({ name, ty });
  }

  /** Functions in the braces of a type, the first parameter of each a value of it. */
  private members(ty: T.Of<"record">, end: Node[]): void {
    const { r } = this;
    const made = r.many(1, 2, () => this.made(this.x.fresh("o"), ty));
    end.splice(0, 1, " {\n", list("decl", "\n", made), "\n}");
  }

  /** Functions that keep what they made, and one that calls it when everything it was made of is gone. */
  private keepers(): void {
    const { r, x } = this;
    const [name, out, params] = [x.fresh("f"), x.fresh("v"), this.unlabelled()];
    const scope: Scope = { vars: params, deep: 2, may: NONE, it: false };
    const calls = r.many(1, 3, () => this.keeper()).map((call) => call(out, scope));
    this.decl(
      `fn ${name}(`,
      written(params),
      `) -> List[Text] = {\nvar ${out}: List[Text] = [];\n`,
      list("stmt", "\n", calls),
      `\nreturn ${out};\n}`,
    );
    this.world.fns.push({ name, params, result: T.listOf(T.TEXT), fails: false, reads: false });
  }

  /** What a layout is in memory and is again, whatever the bytes are. */
  private stored(ty: T.Layout): void {
    const { x } = this;
    const [there, back, whole, bytes] = [x.fresh("f"), x.fresh("f"), { name: x.fresh("n"), ty }, { name: x.fresh("n"), ty: T.BYTES }];
    const scope: Scope = { vars: [whole, bytes], deep: 2, may: NONE, it: false };
    this.decl(`fn ${there}(`, written([whole]), `) -> Bytes = ${whole.name}.encode();`);
    this.decl(
      `fn ${back}(`,
      written([whole, bytes]),
      `) -> List[${ty.name}] = [`,
      list(
        "item",
        ", ",
        this.r.many(2, 4, () => [`(${ty.name}.decode(`, x.encoded(ty, scope), `) else ${whole.name})`]),
      ),
      "];",
    );
    this.world.fns.push(
      { name: there, params: [whole], result: T.BYTES, fails: false, reads: false },
      { name: back, params: [whole, bytes], result: T.listOf(ty), fails: false, reads: false },
    );
    this.decl(`law ${x.fresh("l")}(`, written([whole]), `) = ${ty.name}.decode(${whole.name}.encode()) == ${whole.name};`);
  }

  /**
   * A layout with a field that says how long another is, in bytes or in items: a value of it is made in every way, and some
   * say it wrongly.
   */
  private sized(): void {
    const { r, x, world } = this;
    const [name, size, more, long, text] = [x.fresh("L"), x.fresh("c"), x.fresh("c"), x.fresh("n"), x.fresh("n")];
    const word = T.word(r.one([8, 16]), false);
    const item = r.chance(0.5) ? undefined : r.one<Ty>([T.word(16, true), ...world.types.filter(T.isLayout)]);
    const part = item === undefined ? `Bytes[${size}]` : `Array[${item.name}, ${size}]`;
    this.decl(`${r.one(["", "@endian(big)\n"])}layout ${name}(${size}: ${word.name}, ${more}: ${part});`);
    const items = (n: number): string => `[${Array.from({ length: n }, () => render(T.literal(item ?? T.INT, r))).join(", ")}]`;
    const some = ["", "a", "\\x00\\xff"].map((of, i) => `${name}(${i}, ${more}: ${item === undefined ? `b"${of}"` : items(i)})`);
    // It is made as a whole and never part by part, for the parts go together.
    const ty: Ty = { k: "Id", name, some };
    world.types.push(ty);
    const wide: T.Field = { name: long, ty: T.INT };
    const held: T.Field = { name: text, ty: item === undefined ? T.BYTES : T.listOf(item) };
    const [n, b] = [`${word.name}.wrap(${long} mod 4)`, `${text}.take(3)`];
    const whole = (field: string): T.Field => ({ name: field, ty });
    const own = x.fresh("n");
    const ways: [T.Field[], string][] = [
      [[wide, held], `${name}(${n}, ${more}: ${b})`],
      [[wide, held], `${name}(${more}: ${b}, ${size}: ${n})`],
      [[whole(own), wide], `${own}.with(${size}: ${n})`],
      [[whole(own), held], `${own}.with(${more}: ${b})`],
      [[whole(own), wide, held], `${own}.with(${more}: ${b}, ${size}: ${n})`],
      [[whole(own), { name: text, ty: T.BYTES }], `(${name}.decode(${own}.encode() + ${text}) else ${own})`],
    ];
    for (const [params, body] of ways.filter(() => r.chance(0.6))) {
      const f = x.fresh("f");
      this.decl(`fn ${f}(`, written(params), `) -> ${name} = ${body};`);
      world.fns.push({ name: f, params, result: ty, fails: false, reads: false, asks: true });
    }
  }

  private unlabelled(): T.Field[] {
    return unlabelled(this.params());
  }

  /**
   * A function that makes others of its parameters, of what it binds and of what it loops over, and gives them back: in a
   * list, an Option or a tuple, alone, or put together by a `fold`. What is given calls them and says each answer.
   */
  private keeper(): (out: string, s: Scope) => Node {
    const { r, x } = this;
    const [name, params, from, each, held] = [x.fresh("d"), this.unlabelled(), x.any(), x.any(), x.any()];
    const to = r.chance(0.7) ? T.TEXT : x.any();
    const [all, m, v, f, h] = [x.fresh("v"), x.fresh("m"), x.fresh("v"), x.fresh("h"), x.fresh("h")];
    const outer: Scope = { vars: params, deep: 2, may: NONE, it: false };
    const around: Scope = { ...outer, vars: [...params, { name: m, ty: each }] };
    const bound = (s: Scope): Node => [`let ${v}: ${held.name} = `, x.val(held, s), "; "];
    // One that says all it can see leaves nothing out that is no longer there.
    const made = (s: Scope, first = ""): Node => {
      const { vars } = s;
      if (to.k === "Text") return [`${h} => "${first}${[...vars.map((y) => y.name), h].map((y) => `{${y}}`).join(" ")}"`];
      return x.lambda([from], to, { ...s, deep: 3 }, false);
    };
    const inside: Scope = { ...outer, vars: [...params, { name: v, ty: held }] };
    const both: Scope = { ...around, vars: [...around.vars, { name: v, ty: held }] };
    const some = (): Node => [x.syn(T.listOf(each), { ...outer, deep: 1 }), ".take(3)"];
    const one = arrow(from, to);
    type Call = (kept: Node, told: Node) => Node;
    const alone: Call = (kept, told) => [`let ${f} = `, kept, ";\n", told];
    const [result, body, call] = r.one<() => [string, Node, Call]>([
      () => [
        `List[${one}]`,
        [
          `var ${all}: List[${one}] = [];\nfor ${m} in `,
          some(),
          " {\n",
          bound(around),
          `${all}.push(`,
          made(both),
          `);\n}\nreturn ${all};`,
        ],
        (kept, told) => [`for ${f} in `, kept, " { ", told, " }"],
      ],
      () => [
        `List[${one}]`,
        ["return ", some(), `.map(${m} => { `, bound(around), "return ", made(both), "; });"],
        (kept, told) => [`for ${f} in `, kept, " { ", told, " }"],
      ],
      () => [
        `Option[${one}]`,
        [bound(outer), "return if ", x.val(T.BOOL, outer), " then Some(", made(inside), ") else none;"],
        (kept, told) => ["match ", kept, ` { Some(${f}) => { `, told, " } none => {} }"],
      ],
      () => [
        `(${one}, ${held.name})`,
        [bound(outer), "return (", made(inside), `, ${v});`],
        (kept, told) => ["match ", kept, ` { (${f}, _) => { `, told, " } }"],
      ],
      () => [one, [bound(outer), "return ", made(inside), ";"], alone],
      () => {
        const [g, y] = [x.fresh("h"), x.fresh("y")];
        const next = to.k === "Text" ? [`${h} => "{${g}(${h})} {${m}} {${y}}"`] : [`${h} => ${g}(${h})`];
        const step: Node = [`(${g}, ${m}) => { let ${y}: ${held.name} = `, x.val(held, around), "; return ", next, "; }"];
        return [one, [bound(outer), "return ", some(), ".fold(", made(inside), ", ", step, ");"], alone];
      },
    ])();
    this.decl(`fn ${name}(`, written(params), `) -> ${result} = {\n`, body, "\n}");
    const got = x.fresh("v");
    return (out, s) => {
      const told: Node = [`let ${got} = ${f}(`, x.val(from, s), `);\n${out}.push("{${got}}");`];
      return call([`${name}(`, x.args(params, (p) => x.val(p.ty, s)), ")"], told);
    };
  }

  /** A function that gives one, which reads what the first was given. */
  private maker(): void {
    const { x } = this;
    const [name, params, from, to] = [x.fresh("d"), this.params(), x.any(), x.any()];
    const scope: Scope = { vars: params, deep: 3, may: NONE, it: false };
    this.decl(`fn ${name}(`, written(params), `) -> ${arrow(from, to)} = `, x.lambda([from], to, scope, false), ";");
    this.world.makers.push({ name, params, from, to });
  }

  private state(of?: Ty): void {
    const { r, world } = this;
    const moves = world.types.filter((t) => t.k === "record" && t.fields.some((f) => f.ty.k === "sum"));
    const [name, ty] = [this.x.fresh("s"), of ?? (moves.length > 0 && r.chance(0.3) ? r.one(moves) : this.x.any())];
    const first = T.literal(ty, r);
    this.decl(this.isPersonal && r.chance(0.7) ? "@pii\n" : "", `state ${name}: ${ty.name} = `, first, ";");
    world.states.push({ name, ty, first: render(first) });
  }

  private params(): T.Field[] {
    const { r, x } = this;
    return r.many(0, 3, (i): T.Field => {
      const ty = x.any();
      return { name: x.fresh("n"), ty, ...this.label(), ...(i > 0 && r.chance(0.2) ? { start: this.start(ty) } : {}) };
    });
  }

  /** What a parameter is that nobody gives: a value, or what is worked out at each call and may fail. */
  private start(ty: Ty): Node {
    const { r, x } = this;
    if (r.chance(0.6)) return T.literal(ty, r, 1);
    return x.val(ty, { vars: [], deep: 2, may: { ...NONE, fail: true }, it: false });
  }

  private fn(): void {
    this.decl(this.made(this.x.fresh("f")));
  }

  /** A function, a member of `of` where that is given. */
  private made(name: string, of?: T.Of<"record">): Node {
    const { r, x } = this;
    const params = [...(of === undefined ? [] : [{ name: x.fresh("n"), ty: of }]), ...this.params()];
    const result = x.any();
    const [reads, fails] = [r.chance(0.3), r.chance(0.3)];
    const scope: Scope = { vars: params, deep: r.int(2, 4), may: { read: reads, write: false, fail: fails, emit: false }, it: false };
    const body = r.weighted<() => Node>([
      [4, () => [x.val(result, scope), ";"]],
      [3, () => x.match(result, scope, (vars) => [x.val(result, { ...scope, vars: [...params, ...vars], deep: 1 }), ";"])],
      [6, () => this.body.block(result, scope)],
    ])();
    const memo = !reads && params.length > 0 && r.chance(0.1) ? `@memo(size: ${r.one([1, 3, 100])})\n` : "";
    const whole = of === undefined ? { name } : { name: `${of.name}.${name}`, of: of.name };
    // Before anybody can call it: a contract that calls its own function has no end.
    const contract = this.contract(params, result, reads);
    this.world.fns.push({ ...whole, params, result, fails, reads, asks: render(contract) !== "" });
    // The checker points at what takes memory after all, and that is cut out.
    const budget = memo === "" && T.isSmall(result) && r.chance(0.15) ? ["@alloc(none)\n"] : [];
    return [contract, memo, this.head(...budget), `fn ${name}(`, written(params), `) -> ${result.name} = `, body];
  }

  /** Now and then what a declaration asks of its arguments and says of what it gives. One that is false stops the check. */
  private contract(params: T.Field[], result?: Ty, reads = false): Node {
    const { r, x, world } = this;
    // One value of many breaks the first of these, so a call that breaks it comes after some that do not.
    const claim = (vars: Var[]): Node => {
      const v = r.one(vars);
      if (r.chance(0.6)) return [`${v.name} != `, T.literal(v.ty, r, 1)];
      return x.val(T.BOOL, { vars, deep: 2, may: { ...NONE, read: reads }, it: false });
    };
    const pre = params.length > 0 && r.chance(0.1) ? ["@pre(", claim(params), ")\n"] : "";
    const before = reads && r.chance(0.5) ? world.states.map((s): Var => ({ name: `old(${s.name})`, ty: s.ty })) : [];
    const after = [...params, ...before, ...(result === undefined ? [] : [{ name: "result", ty: result }])];
    const post = after.length > 0 && r.chance(0.1) ? ["@post(", claim(after), ")\n"] : "";
    return [pre, post];
  }

  /** Somebody outside, whom rules tell something and ask something, and the pretend that stands for them. */
  private handler(): void {
    const { r, x, world } = this;
    const [name, pretend, room, kept] = [x.fresh("h"), x.fresh("K"), x.fresh("n"), x.fresh("n")];
    const [what, ...more] = this.params();
    const first = what ?? { name: x.fresh("n"), ty: x.any() };
    const send: Fn = { name: `${name}.send`, params: [first, ...more], result: T.BOOL, fails: false, reads: true };
    const asks = r.many(1, 2, (i): Fn => ({ name: `${name}.ask${i}`, params: this.params(), result: x.any(), fails: false, reads: true }));
    const bare = (f: Fn): string => f.name.slice(name.length + 1);
    this.decl(
      `handler ${name} {\nrule send(`,
      written(send.params),
      ");\n",
      asks.map((f): Node => [`fn ${bare(f)}(`, written(f.params), `) -> ${f.result.name};\n`]),
      `test sent -> ${T.listOf(first.ty).name};\n}`,
    );
    const of = (f: Fn): string => `${f.name}(${f.params.map((p) => p.name).join(", ")})`;
    const own: Var[] = [
      { name: room, ty: T.INT },
      { name: kept, ty: T.listOf(first.ty) },
    ];
    this.decl(
      `handler ${pretend}(${room}: Int = ${r.int(-1, 3)}, ${kept}: mut ${T.listOf(first.ty).name} = []) = {\n`,
      `${of(send)} -> ${kept}.${r.chance(0.7) ? "push(" : "insert(0, "}${first.name});\n`,
      asks.map((f): Node => [`${of(f)} -> `, x.val(f.result, { vars: [...own, ...f.params], deep: 2, may: NONE, it: false }), ";\n"]),
      `${name}.sent -> ${kept};\n}`,
    );
    const [keep, says] = [x.fresh("k"), x.fresh("n")];
    this.decl(`rule ${keep}(${says}: Text) = {\n${LOG}.push(${says});\n}`);
    world.sends.push(send);
    world.fns.push(...asks);
    this.outside = { pretend, heard: `${name}.sent`, keep };
  }

  /** A `fn` that calls itself a few times. */
  private descent(): void {
    const { x } = this;
    const [name, n, acc, result] = [x.fresh("f"), x.fresh("n"), x.fresh("n"), x.any()];
    const params: T.Field[] = [
      // A collection that each step squares is soon more than there is room for.
      { name: n, ty: T.rangeOf(0, T.inside(result).length > 0 ? 2 : 4) },
      { name: acc, ty: result },
    ];
    const scope: Scope = { vars: params, deep: 2, may: NONE, it: false };
    this.decl(
      `fn ${name}(`,
      written(params),
      `) -> ${result.name} = if ${n} == 0 then ${acc} else ${name}(${n} - 1, ${acc}: `,
      x.val(result, scope),
      ");",
    );
    this.world.fns.push({ name, params, result, fails: false, reads: false });
  }

  /** A rule of its own kind: what stands above it, its parameters and what it may do. */
  private ruled(notes: Node, params: T.Field[], may: May, result?: Ty): Fn {
    const { r, x } = this;
    const name = x.fresh("r");
    const asked = { ...may, write: false, emit: false };
    const scope: Scope = { vars: [...params], deep: 3, may, it: false };
    let guard: Node = "";
    if (r.chance(0.3)) {
      const over = params.find((p) => ["Option", "sum", "record", "tuple"].includes(p.ty.k));
      const p = over === undefined || r.chance(0.4) ? undefined : x.pattern(over.ty, 2);
      if (over !== undefined && p !== undefined && !p.sure) {
        guard = [`@guard(${over.name}.is(${p.text}) else Shut)\n`];
        scope.vars.push(...p.vars);
      } else guard = ["@guard(", x.val(T.BOOL, { ...scope, deep: 2, may: asked }), " else ", r.one(["Shut", "Held(4)"]), ")\n"];
    }
    const body = this.body.block(result, scope);
    const access =
      params.length > 0 && r.chance(0.12)
        ? ["@access(", x.val(T.BOOL, { vars: [...params], deep: 2, may: asked, it: false }), r.one(["", " else Gone"]), ")\n"]
        : "";
    this.decl(
      notes,
      access,
      this.contract(params, result, true),
      guard,
      this.head(...((result === undefined || T.isSmall(result)) && r.chance(0.06) ? ["@alloc(none)\n"] : [])),
      `rule ${name}(`,
      written(params),
      ")",
      result === undefined ? "" : ` -> ${result.name}`,
      " = ",
      body,
    );
    return { name, params, result: result ?? T.UNIT, fails: true, reads: true, emits: may.emit };
  }

  /** A rule that changes a place of whoever calls it, and may fail when it has. */
  private lent(): void {
    const { x, world } = this;
    const [name, result] = [x.fresh("r"), x.any()];
    const [place, ...more] = [{ name: x.fresh("n"), ty: x.any() }, ...this.unlabelled()];
    const vars: Var[] = [{ ...place, place: true }, ...more];
    const body = this.body.block(result, { vars, deep: 3, may: { ...ALL, emit: false }, it: false });
    const contract = this.contract([place, ...more], result, true);
    this.decl(
      contract,
      this.head(),
      `rule ${name}(${place.name}: mut ${place.ty.name}`,
      more.length > 0 ? ", " : "",
      written(more),
      `) -> ${result.name} = `,
      body,
    );
    world.lent.push({ name, params: [place, ...more], result, fails: true, reads: true });
  }

  private rule(): void {
    const { r, x } = this;
    const params = this.params();
    const key = params.find((p) => p.start === undefined && T.isKey(p.ty));
    const once = key !== undefined && r.chance(0.1) ? `@idempotent(${key.name})\n` : "";
    this.world.rules.push(this.ruled(once, params, { ...ALL, emit: this.world.events.length > 0 }, x.any()));
  }

  /**
   * A rule that writes a state only where its arguments solve an equation, which hardly a draw does; a law or a contract
   * that nothing is written; and a test with the call that solves it. So a proof of that claim meets a run that breaks it.
   */
  private rarely(): void {
    const { r, x, world } = this;
    const [name, a, b] = [x.fresh("r"), { name: x.fresh("n"), ty: r.one([T.INT, T.TEXT]) }, { name: x.fresh("n"), ty: T.INT }];
    const [size, other] = [r.int(3, a.ty === T.INT ? 900_000 : 40), r.int(3, 900_000)];
    const [by, times] = [r.int(2, 9), r.int(2, 9)];
    const solved = (of: string) => `${of}${a.ty === T.INT ? "" : ".size"} * ${by} + (${other * times - size * by}) == ${b.name} * ${times}`;
    const layouts = world.states.filter((s) => T.isLayout(s.ty));
    const state = r.one(layouts.length > 0 && r.chance(0.5) ? layouts : world.states);
    const scope: Scope = { vars: [a, b], deep: 2, may: { ...ALL, emit: false }, it: false };
    const body = this.body.behind(solved, a, state, scope);
    const isLaw = r.chance(0.6);
    const says = isLaw ? x.fresh("l") : name;
    const post = isLaw ? "" : `@post(${state.name} == old(${state.name}))\n`;
    this.decl(post, this.head(), `rule ${name}(`, written([a, b]), `) -> Int = {\n`, body, `\nreturn ${b.name};\n}`);
    if (isLaw) this.decl(`law ${says}(t: Trace[${name}]) = t.steps.all(z => z.after.${state.name} == z.before.${state.name});`);
    const [was, first] = [x.fresh("g"), a.ty === T.INT ? size : `"${"ab".repeat(20).slice(0, size)}"`];
    const call = `let ${x.fresh("g")} = try_call(${name}(${first}, ${b.name}: ${other}));`;
    this.decl(`test ${says}${MET} = {\nlet ${was} = ${state.name};\n${call}\nassert ${state.name} == ${was};\n}`);
    world.rules.push({ name, params: [a, b], result: T.INT, fails: true, reads: true, emits: false });
  }

  /** Now and then the legal moves of a field that some state holds: a rule makes them, or time does. */
  private flow(): void {
    const { r, x, world } = this;
    const held = world.types.flatMap((h) =>
      h.k === "record" && h.name === h.ctor && world.states.some((s) => s.ty.name.includes(h.name))
        ? h.fields.flatMap((f) => (f.ty.k === "sum" ? [{ of: `${h.name}.${f.name}`, variants: f.ty.variants }] : []))
        : [],
    );
    if (held.length === 0 || !r.chance(0.6)) return;
    const { of, variants } = r.one(held);
    const some = () => r.one(variants).name;
    // Time says no data, and moves on from each once.
    const bare = variants.filter((v) => v.fields.length === 0);
    const left = new Map<string, string>();
    for (const from of bare.length > 0 && r.chance(0.6) ? r.many(1, 3, some) : [])
      left.set(from, `@edge(${from} -> ${r.one(bare).name}, after: ${r.one(["6s", "7s", "1min"])})`);
    const edges = new Set([...left.values(), ...r.many(2, 4, () => `@edge(${some()} -> ${some()}, via: ${r.one(world.rules).name})`)]);
    this.decl([...edges].join("\n"), `\nflow ${x.fresh("L")}(at: ${of});`);
  }

  /** An event with a rule or two that listen to it. */
  private event(): void {
    const { r, x } = this;
    const [name, params] = [x.fresh("e"), this.params().map(({ name, ty }) => ({ name, ty }))];
    this.decl(`event ${name}(`, written(params), ");");
    for (let i = r.int(1, 2); i > 0; i--) this.ruled(`@on(${name})\n`, params, { ...ALL, emit: false });
    if (r.chance(0.3)) {
      this.world.rules.push(this.ruled("", this.params(), { ...ALL, emit: false }, x.any()));
      this.task({ name, params });
    }
    this.world.events.push({ name, params, result: T.BOOL, fails: false, reads: false });
  }

  /**
   * A place that is read and written in one step each, by a rule in the words of a machine: a state, or a part of a record
   * that is there or not. What it is given may fail before the place is asked.
   */
  private cell(): void {
    const { r, x, world } = this;
    const [name, states, n, few] = [x.fresh("r"), x.fresh("s"), x.fresh("n"), x.fresh("f")];
    const ty = r.chance(0.2) ? T.BOOL : T.word(r.one([8, 16, 32, 64]), r.chance(0.5));
    const start = r.chance(0.5) ? "" : ` = ${render(T.literal(ty, r))}`;
    const params: T.Field[] = [{ name: n, ty }];
    let state = states;
    if (r.chance(0.5)) this.decl(`state ${states}: Atomic[${ty.name}]${start};`);
    else {
      const [row, part, no, opens] = [x.fresh("P"), x.fresh("c"), { name: x.fresh("n"), ty: T.rangeOf(1, 3) }, x.fresh("r")];
      this.decl(`type ${row}(${part}: Atomic[${ty.name}]${start === "" ? ` = ${T.least(ty)}` : start});`);
      this.decl(`state ${states}: Map[Int, ${row}];`);
      this.decl(`rule ${opens}(${no.name}: 1..=3) = {\n${states}[${no.name}] = ${row}();\n}`);
      world.rules.push({ name: opens, params: [no], result: T.UNIT, fails: false, reads: true });
      params.push(no);
      state = `${states}[${no.name}].${part}`;
    }
    const least = ty.k === "Bool" ? n : `${n} > ${render(T.literal(ty, r))}`;
    this.decl(`fn ${few}(${n}: ${ty.name}) -> ${ty.name} = {\nif ${least} { fail Many; }\nreturn ${n};\n}`);
    const known = [n];
    const steps = r.many(1, 4, (): Node => {
      const got = x.fresh("v");
      const value = (): string => {
        const of = r.chance(0.7) ? r.one(known) : render(T.literal(ty, r));
        return r.chance(0.2) ? `${few}(${of})` : of;
      };
      const step = r.weighted<() => Node>([
        [3, () => [`let ${got} = ${state}.load(${r.one(["relaxed", "acquire", "seq"])});`]],
        [2, () => `${state}.store(${value()}, ${r.one(["relaxed", "release", "seq"])});`],
        [2, () => `${state}.replace_if(${value()}, new: ${value()}, o: seq)${r.chance(0.6) ? " else fail Late" : ""};`],
        [
          ty.k === "Bool" ? 0 : 3,
          () => `${r.one([`let ${got} = `, ""])}${state}.fetch_add(${value()}, ${r.one(["relaxed", "acquire", "release", "seq"])});`,
        ],
      ])();
      if (/^let /.test(render(step))) known.push(got);
      return step;
    });
    this.decl(
      `rule ${name}(`,
      written(params),
      `) -> ${ty.name} = machine {\n`,
      list("stmt", "\n", steps),
      `\nreturn ${r.one([`${state}.load(seq)`, r.one(known)])};\n}`,
    );
    world.rules.push({ name, params, result: ty, fails: true, reads: true });
  }

  /** What only a backend has: a check that comes to it is blocked on every side. */
  private foreign(): void {
    const { r, x, world } = this;
    const [params, result] = [this.unlabelled(), x.any()];
    const isRule = r.chance(0.5);
    const name = x.fresh(isRule ? "r" : "f");
    const guard =
      isRule && r.chance(0.5) ? ["@guard(", x.val(T.BOOL, { vars: params, deep: 2, may: NONE, it: false }), " else Shut)\n"] : "";
    this.decl(guard, `${isRule ? "rule" : "fn"} ${name}(`, written(params), `) -> ${result.name} = foreign c "lib#${name}";`);
    (isRule ? world.rules : world.fns).push({ name, params, result, fails: isRule, reads: isRule });
  }

  /**
   * A task: rules and tasks one after the other, each rule a commit of its own. `heard`: the event it listens to; then it
   * calls nothing that emits one, or it would be called for ever.
   */
  private task(heard?: Pick<Fn, "name" | "params">): void {
    const { r, x, world } = this;
    const [name, params] = [x.fresh("j"), heard?.params ?? this.params()];
    const rules = heard === undefined ? world.rules : world.rules.filter((f) => f.emits !== true);
    const scope: Scope = { vars: [...params], deep: 1, may: NONE, it: false };
    const steps = r.many(1, 4, (): Node => {
      const f = r.one(rules);
      const got = x.fresh("v");
      const like = rules.filter((g) => g.result.name === f.result.name);
      const [ty, call] = r.weighted<() => [Ty, Node]>([
        [6, () => [f.result, x.call(f, scope)]],
        [
          this.tasks.length > 0 ? 6 : 0,
          () => {
            const other = r.one(this.tasks);
            const call = x.call(other, scope);
            if (other.result === T.UNIT || r.chance(0.6)) return [other.result, call];
            return [other.result, ["(", call, " else ", T.literal(other.result, r, 1), ")"]];
          },
        ],
        [1, () => [f.result, ["race(", x.call(f, scope), ", ", x.call(r.one(like), scope), ")"]]],
        [1, () => [f.result, ["(race(", x.call(f, scope), ", timeout(5s)) else ", T.literal(f.result, r, 1), ")"]]],
        [
          1,
          () => {
            const g = r.one(rules);
            return [T.tupleOf([f.result, g.result]), ["all(", x.call(f, scope), ", ", x.call(g, scope), ")"]];
          },
        ],
      ])();
      if (ty === T.UNIT) return [call, ";"];
      scope.vars.push({ name: got, ty });
      return [`let ${got} = `, call, ";"];
    });
    const result = heard !== undefined || r.chance(0.5) ? T.UNIT : x.any();
    const gives = result === T.UNIT ? "" : ["\nreturn ", x.val(result, { ...scope, deep: 2 }), ";"];
    // With one of these it has a run of its own, which whoever calls it starts, or joins by its key, and waits for.
    const again = r.chance(0.4)
      ? `@assume("each try is one of its own")\n@retry(${r.int(1, 4)}, backoff: ${r.one(["2s", "exponential", "0s"])})\n`
      : "";
    const key = params.find((p) => p.start === undefined && T.isKey(p.ty));
    const once = key !== undefined && r.chance(0.3) ? `@idempotent(${key.name})\n` : "";
    const ends = r.chance(0.15)
      ? `@within(${r.one(["1s", "5s"])}, over: ${result === T.UNIT ? r.one(["stop", "refuse"]) : "refuse"})\n`
      : "";
    const type = result === T.UNIT ? "" : ` -> ${result.name}`;
    const on = heard === undefined ? "" : `@on(${heard.name})\n`;
    this.decl(on, once, again, ends, `task ${name}(`, written(params), `)${type} = {\n`, list("stmt", "\n", steps), gives, "\n}");
    this.tasks.push({ name, params, result, fails: true, reads: true });
  }

  private literals(params: T.Field[]): Node {
    return this.x.args(params, (p) => T.literal(p.ty, this.r));
  }

  /** A check of one `fn` or rule: called with drawn arguments, or with some that are written out. */
  private probe(f: Fn, writes: boolean): void {
    const { r, x } = this;
    const note = x.fresh("k");
    const params = f.params.map(({ ty, label = "" }): T.Field => ({ name: x.fresh("n"), ty, label }));
    const names = params.map((p) => p.name);
    const call: Node = [`${f.name}(`, T.args(f.params, names), ")"];
    const catches = f.fails || writes || r.chance(0.3);
    this.decl(
      `rule ${note}(`,
      written(params),
      ") = {\nlet got = ",
      catches ? ["try_call(", call, ")"] : call,
      `;\n${LOG}.push("{got}");\n}`,
    );
    if (params.length > 0) this.decl(`test ${x.fresh("t")}(`, written(params), `) = {\n${note}(`, T.args(params, names), ");\n}");
    if (params.length > 0 && (f.asks || r.chance(0.2))) this.often(note, params);
    if (params.length > 0 && r.chance(0.2)) {
      const says = T.args(params, names);
      const row = (): Node => [
        "(",
        list(
          "",
          ", ",
          params.map((p) => T.literal(p.ty, r)),
          params.length,
        ),
        ") -> true",
      ];
      const asks = x.val(T.BOOL, { vars: params, deep: 2, may: { ...NONE, read: true }, it: false });
      this.decl(
        "@cases(",
        list("row", ", ", r.many(1, 3, row), 1),
        `)\ntest ${x.fresh("t")}(`,
        written(params),
        `) -> Bool = {\n${note}(`,
        says,
        ");\nreturn ",
        asks,
        ";\n}",
      );
    }
    const test = x.fresh("t");
    this.decl(
      `test ${test} = {\n`,
      list(
        "stmt",
        "\n",
        r.many(
          1,
          3,
          (): Node => [
            `${note}(`,
            T.args(
              params,
              params.map((p) => T.literal(p.ty, r)),
            ),
            ");",
          ],
        ),
      ),
      "\n}",
    );
    this.told.push(test);
  }

  /** The drawn call comes after many others: what is called often runs in another way, and some answers are remembered. */
  private often(note: string, params: T.Field[]): void {
    const { r, x, world } = this;
    const again = params.map(({ ty, label = "" }): T.Field => ({ name: x.fresh("n"), ty, label }));
    const between = r.chance(0.4) ? r.one(world.rules) : undefined;
    this.decl(
      `test ${x.fresh("t")}(`,
      written(again),
      `) = {\nfor ${x.fresh("i")} in 0..<${r.int(12, 16)} {\n${note}(`,
      this.literals(params),
      ");\n",
      between === undefined ? "" : [`let ${x.fresh("g")} = try_call(${between.name}(`, this.literals(between.params), "));\n"],
      `}\n${note}(`,
      T.args(
        params,
        again.map((p) => p.name),
      ),
      ");\n}",
    );
  }

  /** A run of several rules, one after the other, with time and faults between them. */
  private story(): void {
    const { r, x, world } = this;
    const steps = r.many(2, 6, (): Node => {
      const call = (): Node => {
        const f = r.one(world.rules);
        return [`let ${x.fresh("g")} = try_call(${f.name}(`, this.literals(f.params), "));"];
      };
      const choices: [number, () => Node][] = [[6, call]];
      if (world.clock) {
        choices.push([3, () => `clock.advance(${r.one(["7s", "6s", "1min", "1ns"])});`]);
        choices.push([1, () => `random.seed(${r.int(-3, 99)});`]);
      }
      if (r.chance(0.1)) choices.push([1, () => r.one([`store.conflict(${r.int(1, 5)});`, "crash();"])]);
      if (this.tasks.length > 0) {
        const t = r.one(this.tasks);
        choices.push([3, () => [`${t.name}.start(`, this.literals(t.params), ");"]]);
        choices.push([1, () => "tasks.drain();"]);
      }
      return r.weighted(choices)();
    });
    const outside = this.outside;
    if (outside !== undefined) steps.push(`${outside.keep}("{${outside.heard}}");`);
    const state = r.one(world.states);
    const given = r.chance(0.3)
      ? `@given(${r.one(this.told)})\n`
      : outside !== undefined && r.chance(0.4)
        ? `@given(${outside.pretend}(${r.int(-3, 9)}))\n`
        : r.chance(0.2)
          ? [`@given(${state.name} -> `, T.literal(state.ty, r), ")\n"]
          : "";
    const name = x.fresh("t");
    this.decl(given, `test ${name} = {\n`, list("stmt", "\n", steps), "\n}");
    this.told.push(name);
  }

  /** A claim about values, or about the traces of some rules. */
  private law(): void {
    const { r, x, world } = this;
    const drawn = this.params();
    const [name, params] = [x.fresh("l"), drawn.map(({ name, ty }) => ({ name, ty }))];
    // `it`: whether that name is taken already.
    const claim = (vars: Var[], it = false): Node => {
      const [a, b] = [0, 0].map(() => x.val(T.BOOL, { vars: [...params, ...vars], deep: 3, may: NONE, it }));
      return [a ?? "", r.one([" or ", " implies "]), b ?? ""];
    };
    if (r.chance(0.3)) {
      this.decl(`law ${name}(`, written(params), ") =\n  ", claim([]), ";");
      return;
    }
    const calls = [...world.rules, ...this.timers];
    if (calls.length === 0) return;
    const traced = [...new Set(r.many(1, 3, () => r.one(calls).name))];
    if (r.chance(0.15)) {
      const two = `(a: Trace[${traced.join(" | ")}], b: Trace[${traced.join(" | ")}]`;
      const ends = (w: string): Var[] => [
        ...world.states.map((s) => ({ name: `${w}.states.last.${s.name}`, ty: s.ty })),
        { name: `${w}.steps.size`, ty: T.INT },
        { name: `(${w}.steps.map(z => z.reply) == ${w === "a" ? "b" : "a"}.steps.map(z => z.reply))`, ty: T.BOOL },
      ];
      this.decl(`law ${name}${two}`, params.length > 0 ? ", " : "", written(params), ") =\n  ", claim([...ends("a"), ...ends("b")]), ";");
      return;
    }
    const state = r.one(world.states);
    const given = r.chance(0.8)
      ? ""
      : r.chance(0.5)
        ? `@given(${r.one(this.told)})\n`
        : [`@given(${state.name} -> `, T.literal(state.ty, r), ")\n"];
    const head = [given, `law ${name}(t: Trace[${traced.join(" | ")}]`, params.length > 0 ? ", " : "", written(params), ") =\n  "];
    const of = (w: string): Var[] => world.states.map((s) => ({ name: `${w}.${s.name}`, ty: s.ty }));
    if (r.chance(0.15)) {
      const comes = r.one(["t.eventually(", "t.within(6s, ", "t.within(0s, "]);
      const then = r.chance(0.5) ? "it" : "z";
      this.decl(head, "t.states.all(w => ", comes, then === "z" ? "z => " : "", claim([...of("w"), ...of(then)], true), "));");
      return;
    }
    this.decl(
      head,
      r.chance(0.5)
        ? ["t.states.all(w => ", claim(of("w")), ");"]
        : ["t.steps.all(s => ", claim([...of("s.before"), ...of("s.after"), { name: "s.reply.is(Ok(_))", ty: T.BOOL }]), ");"],
    );
  }
}

/** Program `index` of a seed. */
export const program = (seed: number, index: number): Node => new Program(new Rng(seed, index)).make();
