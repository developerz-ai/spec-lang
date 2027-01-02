// Shops whose task reads a place, asks somebody outside, and books: what is booked is what was read, is made of it or is
// chosen by it, in the same step or in another one, in a rule, a called task or a listener.
import type { Rng } from "../rng.ts";

type Ty = "Int" | "Time" | "Stage" | "List[Int]" | "Order" | "Bill" | "Text";
/** What a task reads and books: `none` is what stands there for an order that nobody has begun. */
type Place = { name: string; ty: Ty; none: string };
/** What a statement can name, and how deep it stands. */
type Env = { vars: { name: string; ty: Ty }[]; item?: string; depth: number };

/** A line, or the head of a block; `other` stands behind its `else`. */
export type Stmt = { head: string; body?: Stmt[]; other?: Stmt[] };
export type Task = { name: string; notes: string[]; params: string; body: Stmt[] };
/** `decls` by their names, `tasks` with `settle` as the last; of both only what is named somewhere is written down. */
export type Shop = { decls: Map<string, string>; places: string[]; given: string; tasks: Task[] };

const RETRY = /^@retry/;

const NOBODY = "Order(100, got: 0, stage: New, items: [])";
/** A bill stands under its own number, `bills[to.id] = to`. */
const NO_BILL = "Bill(order, sum: 0, is_open: true)";
const OF_ANOTHER = { Order: `(orders[8] else ${NOBODY})`, Bill: "(bills[8] else Bill(8, sum: 0, is_open: true))" };
const PLACES: Record<string, Place> = {
  count: { name: "count", ty: "Int", none: "0" },
  got: { name: "got", ty: "Int", none: "0" },
  due: { name: "due", ty: "Int", none: "100" },
  // One number for the whole shop.
  last: { name: "last", ty: "Int", none: "0" },
  until: { name: "until", ty: "Time", none: "0s" },
  stage: { name: "stage", ty: "Stage", none: "New" },
  items: { name: "items", ty: "List[Int]", none: "[]" },
  orders: { name: "orders", ty: "Order", none: NOBODY },
  bills: { name: "bills", ty: "Bill", none: NO_BILL },
  label: { name: "label", ty: "Text", none: '""' },
};
export const noneOf = (place: string): string => PLACES[place]?.none ?? "none";
/** The places of one shop: few, so that what is read is what is written. */
const SHOPS: [number, string[]][] = [
  [3, ["count"]],
  [2, ["until"]],
  [2, ["due"]],
  [2, ["stage"]],
  [2, ["items"]],
  [1, ["last"]],
  [2, ["due", "got"]],
  [1, ["until", "count"]],
  [1, ["stage", "items"]],
  [1, ["last", "count"]],
  [6, ["orders"]],
  [2, ["orders", "count"]],
  [2, ["orders", "label"]],
  [4, ["bills"]],
  [2, ["bills", "count"]],
  [2, ["label"]],
];
/** What `begin` writes to each. */
const BEGIN: Record<string, string> = {
  count: "count[order] = n;",
  got: "got[order] = n;",
  due: "due[order] = n * 50;",
  last: "last = n;",
  until: "until[order] = n * 1d;",
  stage: "stage[order] = if n > 1 then Taken else New;",
  items: "items[order] = [n, 4];",
  orders: "orders[order] = Order(n * 100, got: n, stage: New, items: [n]);",
  bills: "bills[order] = Bill(order, sum: n, is_open: true);",
  label: 'label[order] = "{n}";',
};
/** What every shop could have. */
const DECLS: [string, string][] = [
  ["Stage", "type Stage = New | Taken | Shipped | Done;"],
  ["Gone", 'error Gone = "nothing is there";'],
  ["Order", "type Order(total: Int, got: Int, stage: Stage, items: List[Int]);"],
  ["Bill", "type Bill(id: No, sum: Int, is_open: Bool);"],
  ["OTHER", 'const OTHER: Url = url"https://other.example/";'],
  ["keyed", 'fn keyed(key: Text) -> Map[Text, Text] = Map("Idempotency-Key" -> key);'],
  ...Object.values(PLACES).map((p): [string, string] => [
    p.name,
    p.name === "last" ? "state last: Int = 0;" : `state ${p.name}: Map[No, ${p.ty}];`,
  ]),
  ["paid", "state paid: Set[No];"],
  ["notes", "state notes: List[Text];"],
  ["whose", "state whose: Map[Int, No];"],
  ["next_stage", "fn next_stage(s: Stage) -> Stage = match s { New => Taken; Taken => Shipped; Shipped => Done; Done => Done; }"],
  ["says", "fn says[T](x: T) -> T = x;"],
  ["either", "fn either[T](x: T, y: T, first: Bool) -> T = if first then x else y;"],
  ["bump", "rule bump(x: mut Int, by: Int) = { x = x + by; }"],
  ["add_to", "rule add_to(x: mut List[Int], item: Int) = { x.push(item); }"],
  ["note", "rule note(order: No) = { paid.insert(order); }"],
  ["forget", "rule forget(order: No) = { paid.remove(order); }"],
  ["jot", 'rule jot(order: No, what: Text) = { notes.push("{order}: {what}"); }'],
  ["booked", "@idempotent((order, nr))\nrule booked(order: No, nr: Int) = { whose[nr] = order; }"],
];

/** Draws one shop. */
class Drawing {
  readonly decls = new Map(DECLS);
  readonly places: Place[];
  readonly tasks: Task[] = [];
  private named = 0;
  private calls = 0;

  constructor(private readonly r: Rng) {
    this.places = r.weighted(SHOPS).map((name) => PLACES[name] as Place);
  }

  private fresh(of: string): string {
    return `${of}${++this.named}`;
  }

  private of(ty: Ty): Place[] {
    return this.places.filter((p) => p.ty === ty);
  }

  /** The places that have an entry for each order. */
  private maps(): Place[] {
    return this.places.filter((p) => p.name !== "last");
  }

  /** What is drawn of the choices that there are; `false` is none. */
  private pick<T>(...choices: (readonly [number, () => T] | false)[]): T {
    return this.r.weighted(choices.filter((c) => c !== false))();
  }

  private rule(name: string, text: string): string {
    if (!this.decls.has(name)) this.decls.set(name, text);
    return name;
  }

  /** What stands at the place now, as a value. */
  private now(p: Place): string {
    return p.name === "last" ? "last" : `(${p.name}[order] else ${p.none})`;
  }

  private at(p: Place): string {
    return p.name === "last" ? "last" : `${p.name}[order]`;
  }

  /** A place as it is read: where it stands, by a `fn`, by a rule, which is a step, or by a `match`. */
  private read(p: Place, before: Stmt[]): string {
    const bound = (value: string): string => {
      const x = this.fresh("seen");
      before.push({ head: `let ${x} = ${value};` });
      return x;
    };
    return this.pick(
      [6, () => this.now(p)],
      p.ty === "Bill" && [3, () => `(bills.values.find(b => b.id == order) else ${p.none})`],
      [1, () => `${this.rule(`${p.name}_of`, `fn ${p.name}_of(order: No) -> ${p.ty} = ${this.now(p)};`)}(order)`],
      [1, () => bound(`${this.rule(`look_${p.name}`, `rule look_${p.name}(order: No) -> ${p.ty} = ${this.now(p)};`)}(order)`)],
      p.name !== "last" && [1, () => this.matched(p, before)],
      [
        1,
        () =>
          bound(`${this.rule(`kept_${p.name}`, `@idempotent(order)\nrule kept_${p.name}(order: No) -> ${p.ty} = ${this.now(p)};`)}(order)`),
      ],
    );
  }

  private matched(p: Place, before: Stmt[]): string {
    const [x, v] = [this.fresh("seen"), this.fresh("v")];
    before.push({ head: `let ${x} = match ${p.name}.get(order) { Some(${v}) => ${v}; none => ${p.none}; }` });
    return x;
  }

  private literal(ty: Ty): string {
    const n = `${this.r.int(1, 5)}`;
    const of: Record<Ty, string> = {
      Int: n,
      Time: this.r.one(["1d", "30d", "60d"]),
      Stage: this.r.one(["Taken", "Shipped", "Done"]),
      "List[Int]": `[${n}]`,
      Order: NOBODY,
      Bill: `Bill(order, sum: ${n}, is_open: false)`,
      Text: this.r.one(['"a"', '"done"']),
    };
    return of[ty];
  }

  /** A value of the type; what has to stand before it goes to `before`. */
  private value(ty: Ty, env: Env, before: Stmt[], deep = 0): string {
    const own = env.vars.filter((v) => v.ty === ty);
    const lists = env.vars.filter((v) => v.ty === "List[Int]");
    const field: Partial<Record<Ty, string[]>> = { Int: ["got", "got", "total"], Stage: ["stage"], "List[Int]": ["items"] };
    const fields = field[ty];
    const bills = this.of("Bill").length > 0;
    return this.pick(
      own.length > 0 && [8, () => this.r.one(own).name],
      this.of(ty).length > 0 && [2, () => this.read(this.r.one(this.of(ty)), before)],
      this.of("Order").length > 0 && fields !== undefined && [6, () => `${this.value("Order", env, before, 2)}.${this.r.one(fields)}`],
      bills && ty === "Int" && [6, () => `${this.value("Bill", env, before, 2)}.sum`],
      [1, () => this.literal(ty)],
      ty === "Int" && env.item !== undefined && [4, () => env.item as string],
      ty === "Int" && lists.length > 0 && [3, () => this.r.one([".size", ".sum()"].map((end) => `${this.r.one(lists).name}${end}`))],
      ty === "Int" && deep > 0 && [1, () => this.ofAll()],
      deep < 2 && [5, () => this.made(ty, env, before, deep)],
      deep < 2 && [4, () => this.passed(ty, env, before, deep)],
      deep === 0 && [
        1,
        () => {
          const [then, other] = [this.value(ty, env, before, 1), this.value(ty, env, before, 1)];
          return `(if ${this.condition(env, before)} then ${then} else ${other})`;
        },
      ],
    );
  }

  /** What all entries of a place say together. */
  private ofAll(): string {
    const p = this.r.one(this.maps().concat({ name: "paid", ty: "Text", none: "" }));
    const keys = p.name === "paid" ? "paid" : `${p.name}.keys`;
    return this.pick(
      [3, () => `${p.name}.size`],
      [1, () => `${keys}.filter(k => k == order).size`],
      p.ty === "Int" && [3, () => `${p.name}.values.sum()`],
      p.ty === "Int" && [1, () => `(${p.name}.values.max() else 0)`],
      p.ty === "Bill" && [3, () => "bills.values.sum(it.sum)"],
      p.ty === "Bill" && [2, () => "bills.values.filter(it.is_open).size"],
    );
  }

  /** A value that is made of another one. */
  private made(ty: Ty, env: Env, before: Stmt[], deep: number): string {
    const e = this.value(ty, env, before, deep + 1);
    const n = () => this.value("Int", env, before, deep + 1);
    const made: Record<Ty, () => string> = {
      Int: () => this.r.one([`(${e} + 1)`, `(${e} - 50)`, `(${e} + ${n()})`, `${e}.max(3)`, `${e}.min(3)`, `(${e} * 2)`]),
      Time: () => this.r.one([`(${e} + 30d)`, `(${e} + 30d)`, `${e}.max(1d)`]),
      Stage: () => `next_stage(${e})`,
      "List[Int]": () => this.r.one([`(${e} + [${n()}])`, `${e}.take(2)`, `${e}.drop(1)`]),
      Text: () => (this.r.chance(0.3) ? `${e}.take(2)` : `"{${this.hole(e, before)}}a"`),
      // One that is read for another order is another record with all its fields.
      Order: () =>
        `${this.r.chance(0.4) ? OF_ANOTHER.Order : e}.with(${this.pick(
          [2, () => `got: ${n()}`],
          [1, () => `stage: ${this.value("Stage", env, before, deep + 1)}`],
          [1, () => `items: ${this.value("List[Int]", env, before, deep + 1)}`],
        )})`,
      Bill: () => `${this.r.chance(0.2) ? OF_ANOTHER.Bill : e}.with(${this.r.chance(0.7) ? `sum: ${n()}` : "is_open: false"})`,
    };
    return made[ty]();
  }

  /** The same value, by another way: through a call, a lambda, a tuple, an Option, a `var`, a loop. */
  private passed(ty: Ty, env: Env, before: Stmt[], deep: number): string {
    const e = this.value(ty, env, before, deep + 1);
    const bound = (of: string, value: string, mut = false): string => {
      const x = this.fresh(of);
      before.push({ head: `${mut ? "var" : "let"} ${x} = ${value};` });
      return x;
    };
    const [a, b] = [this.fresh("a"), this.fresh("b")];
    const chosen = () => this.r.one(["order > 3", "order < 3"]);
    return this.pick(
      [2, () => `says[${ty}](${e})`],
      [2, () => `either[${ty}](${e}, y: ${this.value(ty, env, before, 2)}, first: ${chosen()})`],
      [2, () => `([1].map(${a} => ${e}).first else ${e})`],
      ty === "Int" && [2, () => `[1, 2].fold(${e}, (${a}, ${b}) => ${a} + ${b})`],
      [
        2,
        () => {
          const x = this.fresh("pair");
          before.push({ head: `let ${x} = match (${e}, 1) { (${a}, _) => ${a}; }` });
          return x;
        },
      ],
      [2, () => `(${bound("option", `Some(${e})`)} else ${this.literal(ty)})`],
      [
        2,
        () => {
          const x = bound("var_", e, true);
          const other = this.value(ty, env, before, 2);
          if (this.r.chance(0.5)) before.push({ head: `if ${chosen()}`, body: [{ head: `${x} = ${other};` }] });
          return x;
        },
      ],
      ty === "Int" && [
        2,
        () => {
          const x = bound("sum", "0", true);
          before.push({ head: `for ${a} in [${e}, 1]`, body: [{ head: `${x} = ${x} + ${a};` }] });
          return x;
        },
      ],
    );
  }

  /** What may stand between braces in a text: no other text does. */
  private hole(e: string, before: Stmt[]): string {
    if (!e.includes('"')) return e;
    const x = this.fresh("text");
    before.push({ head: `let ${x} = ${e};` });
    return x;
  }

  private condition(env: Env, before: Stmt[]): string {
    const has = (ty: Ty) => env.vars.some((v) => v.ty === ty) || this.of(ty).length > 0;
    const of = (ty: Ty) => this.value(ty, env, before, 2);
    const isRecord = this.of("Order").length > 0;
    const maps = this.maps().map((p) => p.name);
    const place = () => this.r.one(maps);
    return this.pick(
      maps.length > 0 && [2, () => `order in ${place()}`],
      maps.length > 0 && [2, () => `not (order in ${place()})`],
      maps.length > 0 && [1, () => `${place()}.get(order).is(Some(_))`],
      maps.length > 0 && [1, () => `${place()}.get(order) ${this.r.one(["==", "!="])} none`],
      maps.length > 0 && [1, () => `${place()}.keys.any(k => k == order)`],
      [1, () => "paid.any(k => k == order)"],
      this.of("Bill").length > 0 && [2, () => `${of("Bill")}.is_open`],
      [1, () => "order in paid"],
      [2, () => "not (order in paid)"],
      (isRecord || has("Int")) && [3, () => `${of("Int")} ${this.r.one(["> 1", "< 3", "== 0", ">= 100", "> 0"])}`],
      (isRecord || has("Stage")) && [3, () => `${of("Stage")} ${this.r.one(["==", "!="])} ${this.r.one(["New", "Taken", "Shipped"])}`],
      (isRecord || has("List[Int]")) && [2, () => `${of("List[Int]")}.size ${this.r.one(["< 3", "> 1", "== 0"])}`],
      has("Time") && [2, () => `${of("Time")} ${this.r.one(["<", ">="])} ${this.r.one(["1d", "2d", "31d"])}`],
      has("Text") && [2, () => `${of("Text")} ${this.r.one(["==", "!="])} ${this.r.one(['""', '"a"', '"2a"'])}`],
    );
  }

  /** A value of the place that is one step on. */
  private grown(p: Place): string {
    const old = this.now(p);
    const on: Record<Ty, string> = {
      Int: `${old} + 1`,
      Time: `${old} + 30d`,
      Stage: `next_stage(${old})`,
      "List[Int]": `${old} + [1]`,
      Text: `${old}.take(9)`,
      Bill: `${old}.with(sum: ${old}.sum + 50)`,
      Order: `${old}.with(${this.r.one([`got: ${old}.got + 50`, `stage: next_stage(${old}.stage)`, `items: ${old}.items + [1]`])})`,
    };
    return on[p.ty];
  }

  /** The body of a rule that sets the place to `to`, by one of the ways there are to it. */
  private setting(p: Place): string {
    const at = this.at(p);
    const by = `place_${{ Int: "n", Time: "t", Stage: "s", "List[Int]": "l", Order: "o", Bill: "b", Text: "x" }[p.ty]}`;
    return this.pick(
      p.ty === "Bill" && [8, () => "bills[to.id] = to;"],
      [3, () => `${at} = to;`],
      [2, () => `${this.rule(`into_${p.name}`, `rule into_${p.name}(order: No, to: ${p.ty}) = { ${at} = to; }`)}(order, to: to);`],
      [
        2,
        () => {
          this.rule(by, `rule ${by}(x: mut ${p.ty}, to: ${p.ty}) = { x = to; }`);
          return p.name === "last"
            ? `${by}(mut last, to: to);`
            : `if ${p.name}.get(order) == none { ${at} = to; } else { ${by}(mut ${at}, to: to); }`;
        },
      ],
      [1, () => `if to != ${this.now(p)} { ${at} = to; }`],
      p.name !== "last" && [1, () => `for one in ${p.name}.keys { if one == order { ${p.name}[one] = to; } }`],
      p.ty === "Order" && [
        3,
        () => "match orders.get(order) { Some(_) => { orders[order].got = to.got; orders[order].stage = to.stage; } none => { } }",
      ],
      p.ty === "Order" && [2, () => "orders[order].items = to.items;"],
    );
  }

  /** What a task or a step asks before it begins. It is so in a shop that `begin` was called for. */
  private guard(): string {
    const isNew = "not (order in paid)";
    const there = this.maps().map((p) => `order in ${p.name}`);
    return `@guard(${this.r.one([isNew, ...there])} else Gone)\n`;
  }

  /** A step that books: a call of a rule that writes the place. */
  private booking(env: Env, before: Stmt[]): string {
    const p = this.r.one(this.places);
    const [at, old] = [this.at(p), this.now(p)];
    const n = () => this.value("Int", env, before);
    const NR = "@idempotent((order, nr))\n";
    const step = (name: string, params: string, body: string, given: string, notes = ""): string => {
      const [guard, of] = this.r.chance(0.08) ? [this.guard(), `guarded_${name}`] : ["", name];
      this.rule(of, `${guard}${notes}rule ${of}(order: No${params}) = { ${body} }`);
      return `${of}(order${given})`;
    };
    const guard = this.r.weighted([
      [5, ""],
      [1, "if order in paid { return; } "],
      [1, `if ${p.name === "last" ? "last > 100" : `${p.name}.get(order) == none`} { return; } `],
    ]);
    const isNumber = p.ty === "Int";
    const isRecord = p.ty === "Order";
    const numbers = this.of("Int").filter((x) => x.name !== "last");
    const [from, to] = numbers;
    return this.pick(
      [8, () => step(`set_${p.name}`, `, to: ${p.ty}`, this.setting(p), `, to: ${this.value(p.ty, env, before)}`)],
      [3, () => step(`grow_${p.name}`, "", `${guard}${at} = ${this.grown(p)};`, "")],
      [1, () => step(`grow_${p.name}_once`, "", `${at} = ${this.grown(p)};`, "", "@idempotent(order)\n")],
      [1, () => step(`grow_${p.name}_nr`, ", nr: Int", `${at} = ${this.grown(p)};`, `, nr: ${n()}`, NR)],
      [
        2,
        () => step(`set_${p.name}_nr`, `, nr: Int, to: ${p.ty}`, `${at} = to;`, `, nr: ${n()}, to: ${this.value(p.ty, env, before)}`, NR),
      ],
      isNumber && [3, () => step(`add_${p.name}`, ", by: Int", `${at} = ${old} + by;`, `, by: ${n()}`)],
      isNumber && [1, () => step(`most_${p.name}`, ", of: Int", `${at} = ${old}.max(of);`, `, of: ${n()}`)],
      isNumber && [
        1,
        () => step(`swap_${p.name}`, ", from: Int, to: Int", `if ${old} == from { ${at} = to; }`, `, from: ${n()}, to: ${n()}`),
      ],
      isNumber && [2, () => step(`bump_${p.name}`, ", by: Int", `${at} = ${old}; bump(mut ${at}, by: by);`, `, by: ${n()}`)],
      p.ty === "List[Int]" && [4, () => step(`push_${p.name}`, ", item: Int", `${at} = ${old} + [item];`, `, item: ${n()}`)],
      p.ty === "List[Int]" && [
        2,
        () => step(`push_${p.name}_new`, ", item: Int", `if not (item in ${old}) { ${at} = ${old} + [item]; }`, `, item: ${n()}`),
      ],
      p.ty === "List[Int]" && [
        2,
        () => step(`append_${p.name}`, ", item: Int", `${at} = ${old}; add_to(mut ${at}, item: item);`, `, item: ${n()}`),
      ],
      isRecord && [5, () => step("add_got", ", by: Int", `let was = ${old}; ${at} = was.with(got: was.got + by);`, `, by: ${n()}`)],
      isRecord && [4, () => step("set_got_of", ", to: Int", "orders[order].got = to;", `, to: ${n()}`)],
      isRecord && [
        4,
        () => step("set_stage_of", ", to: Stage", `${at} = ${old}.with(stage: to);`, `, to: ${this.value("Stage", env, before)}`),
      ],
      isRecord && [6, () => step("copy_nr", ", nr: Int", `${at} = ${OF_ANOTHER.Order}.with(got: nr);`, `, nr: ${n()}`, NR)],
      isRecord && [2, () => step("push_item_of", ", item: Int", "orders[order].items.push(item);", `, item: ${n()}`)],
      p.name !== "last" && [1, () => step(`clear_${p.name}`, "", `${p.name}.remove(order);`, "")],
      [
        2,
        () => {
          this.rule(`grown_${p.name}`, `event grown_${p.name}(order: No, to: ${p.ty});`);
          const heard = this.r.chance(0.5) ? "to" : this.grown(p);
          this.rule(`on_${p.name}`, `@on(grown_${p.name})\nrule on_${p.name}(order: No, to: ${p.ty}) = { ${at} = ${heard}; }`);
          return step(`tell_${p.name}`, `, to: ${p.ty}`, `grown_${p.name}.emit(order, to: to);`, `, to: ${this.value(p.ty, env, before)}`);
        },
      ],
      from !== undefined &&
        to !== undefined && [
          6,
          () =>
            step("move", ", by: Int", `${this.at(from)} = ${this.now(from)} - by; ${this.at(to)} = ${this.now(to)} + by;`, `, by: ${n()}`),
        ],
      [1, () => `jot(order, what: "{${this.hole(this.value(p.ty, env, before), before)}}")`],
      p.ty === "Bill" && [3, () => step("add_sum", ", by: Int", `bills[order].sum = ${old}.sum + by;`, `, by: ${n()}`)],
      p.ty === "Bill" && [3, () => step("shut_nr", ", nr: Int", `${at} = ${old}.with(is_open: false, sum: nr);`, `, nr: ${n()}`, NR)],
      this.maps().length > 0 && [1, () => this.sweep()],
      [2, () => "note(order)"],
      [1, () => "forget(order)"],
      [1, () => `booked(order, nr: ${n()})`],
    );
  }

  /**
   * Somebody outside is asked. What is meant stands before ` ~ `, and what is only said behind it. Where nobody answers the
   * same may be asked once more at once, under the same key or under another one.
   */
  private call(env: Env, before: Stmt[]): string {
    const site = `${this.r.one(["charge", "mail", "tell", "ship"])}${++this.calls}`;
    const item = env.item === undefined ? "" : ` {${env.item}}`;
    const said = this.r.chance(0.35) ? ` ~ {${this.hole(this.value(this.r.one(this.places).ty, env, before, 1), before)}}` : "";
    const key = `${site}-{order}${item.replace(" ", "-")}`;
    const where = this.r.chance(0.1) ? "OTHER" : "at";
    const under = (key: string) => `headers: ${this.headers(key, before)}, `;
    const asked = (headers: string) => `http.call(${where}, body: "${site} {order}${item}${said}", ${headers}inside: true)`;
    if (this.r.chance(0.08)) {
      const [first, again] = [asked(under(key)), asked(under(this.r.chance(0.5) ? key : `again-${key}`))];
      return this.pick([1, () => `(${first} else ${again})`], [1, () => `match try_call(${first}) { Ok(r) => r; Err(_) => ${again}; }`]);
    }
    return asked(this.r.chance(0.35) ? under(key) : "");
  }

  /** The map with the key of a call, by one of the ways there are to it. */
  private headers(key: string, before: Stmt[]): string {
    const map = (key: string) => `Map("Idempotency-Key" -> ${key})`;
    const bound = (of: string, value: string, isVar = false): string => {
      const x = this.fresh(of);
      before.push({ head: `${isVar ? "var" : "let"} ${x} = ${value};` });
      return x;
    };
    const steady = this.places.filter((p) => p.ty !== "Text");
    return this.pick(
      [6, () => map(`"${key}"`)],
      [2, () => map(bound("key", `"${key}"`))],
      [2, () => `keyed("${key}")`],
      [1, () => bound("heads", map(`"${key}"`))],
      [1, () => `keyed("{run.key}-${key}")`],
      [1, () => `(if order in paid then ${map(`"${key}"`)} else keyed("${key}"))`],
      [1, () => map(`${bound("names", `Map("this" -> "${key}")`)}["this"]`)],
      [
        1,
        () => {
          const x = bound("heads", `Map("Idempotency-Key" -> "${key}", "X-From" -> "shop")`, true);
          before.push({ head: `${x}.remove("X-From");` });
          return x;
        },
      ],
      [
        1,
        () => {
          const x = bound("heads", 'Map("X-From" -> "shop")', true);
          before.push({ head: `${x}["Idempotency-Key"] = "${key}";` });
          return x;
        },
      ],
      steady.length > 0 && [
        1,
        () => {
          const p = this.r.one(steady);
          const name = `key_by_${p.name}`;
          this.rule(name, `@idempotent(order)\nrule ${name}(order: No) -> Text = "{${this.now(p)}}";`);
          return map(`"${key}-{${bound("kept", `${name}(order)`)}}"`);
        },
      ],
    );
  }

  private statement(env: Env): Stmt[] {
    const { r } = this;
    const before: Stmt[] = [];
    const isTop = env.depth < 2;
    const lets = (of: string, ty: Ty, value: string): Stmt[] => {
      const x = this.fresh(of);
      env.vars.push({ name: x, ty });
      return [...before, { head: `let ${x} = ${value}${value.startsWith("match ") ? "" : ";"}` }];
    };
    const inner = (item = env.item, vars = env.vars): Env => ({
      vars: [...vars],
      depth: env.depth + 1,
      ...(item === undefined ? {} : { item }),
    });
    const numbers = this.of("Int");
    return this.pick<Stmt[]>(
      [
        5,
        () => {
          const p = r.one(this.places);
          return lets("x", p.ty, r.chance(0.7) ? this.read(p, before) : this.value(p.ty, env, before));
        },
      ],
      [
        2,
        () => {
          const p = r.one(this.places);
          const name = `take_${p.name}`;
          if (p.name === "last") {
            this.rule(name, "rule take_last() -> Int = { last = last + 1; return last; }");
            return lets("nr", "Int", "take_last()");
          }
          if (p.ty === "Int" && r.chance(0.5)) {
            const key = r.chance(0.3) ? "@idempotent(order)\n" : "";
            this.rule(name, `${key}rule ${name}(order: No) -> Int = { ${this.at(p)} = ${this.now(p)} + 1; return ${this.at(p)}; }`);
            return lets("nr", "Int", `${name}(order)`);
          }
          const x = this.fresh("option");
          before.push({ head: `let ${x} = ${p.name}.get(order);` });
          if (r.chance(0.5)) {
            const of: Stmt[] = [];
            const then = r.chance(0.5) ? "return" : this.booking(env, of);
            before.push({ head: `if ${x} == none`, body: [...of, { head: `${then};` }] });
          }
          return lets("x", p.ty, `${x} else ${p.none}`);
        },
      ],
      this.maps().length > 0 && [3, () => this.needing(lets)],
      isTop && this.maps().length > 0 && [1, () => this.found(env, inner)],
      [6, () => [...before, ...this.asking(env)]],
      [
        6,
        () => {
          const step = this.booking(env, before);
          return [...before, { head: `${step};` }];
        },
      ],
      isTop && [
        3,
        () => {
          const asks = this.condition(env, before);
          const out: Stmt[] = [{ head: r.one(["return;", "return;", "fail Gone;"]) }];
          if (r.chance(0.15)) {
            const ways = [this.block(inner()), r.chance(0.5) ? [{ head: "return;" }] : this.block(inner())] as const;
            return [
              ...before,
              { head: `match ${asks}`, body: ["true", "false"].map((is, i) => ({ head: `${is} =>`, body: ways[i] ?? [] })) },
            ];
          }
          const goesHome: Stmt[] = r.chance(0.25) ? [{ head: "return;" }] : [];
          const body = r.chance(0.3) ? out : [...this.block(inner()), ...goesHome];
          const other = r.chance(0.4) ? { other: body !== out && r.chance(0.5) ? out : this.block(inner()) } : {};
          return [...before, { head: `if ${asks}`, body, ...other }];
        },
      ],
      isTop && env.item === undefined && [2, () => this.loop(env, inner)],
      isTop && env.item === undefined && this.maps().length > 0 && [2, () => this.overAll()],
      isTop && (this.of("Stage").length > 0 || this.of("Order").length > 0) && [2, () => this.byStage(env, before, inner)],
      [1, () => this.besideEachOther(env)],
      [1, () => this.looking(inner)],
      isTop &&
        env.item === undefined &&
        numbers.length > 0 && [
          1,
          () => {
            const p = r.one(numbers);
            const x = this.fresh("x");
            // One that sets it whatever stands there: the loop has to end.
            const name = `reach_${p.name}`;
            this.rule(name, `rule ${name}(order: No, to: Int) = { ${this.at(p)} = to; }`);
            const body = this.block(inner(x, [...env.vars, { name: x, ty: "Int" }]));
            const on = { head: `${name}(order, to: ${x} + 1);` };
            return [{ head: `while ${this.now(p)} < 3`, body: [{ head: `let ${x} = ${this.now(p)};` }, ...body, on] }];
          },
        ],
      env.depth === 0 && this.tasks.length < 2 && [1, () => this.part(env)],
    );
  }

  /** What stands at a place, and a failure where nothing does: a way out that no `if` shows. */
  private needing(lets: (of: string, ty: Ty, value: string) => Stmt[]): Stmt[] {
    const p = this.r.one(this.maps());
    const value = `${p.name}[order] else fail Gone`;
    const name = `need_${p.name}`;
    return this.pick(
      [4, () => lets("x", p.ty, value)],
      [2, () => lets("x", p.ty, `match ${p.name}.get(order) { Some(v) => v; none => fail Gone; }`)],
      [
        2,
        () => {
          this.rule(name, `@fails(Gone)\nfn ${name}(order: No) -> ${p.ty} = ${value};`);
          return lets("x", p.ty, `${name}(order)`);
        },
      ],
    );
  }

  /** What stands at a place for `e`: what it is in the second try too, or one more than there was. */
  private other(p: Place, e: string): string {
    const less: Partial<Record<Ty, string>> = { Int: "3", Order: `${e}.with(got: 3)`, Bill: `${e}.with(is_open: false)` };
    const more: Partial<Record<Ty, string>> = {
      Int: `${e} + 1`,
      Order: `${e}.with(got: ${e}.got + 1)`,
      Bill: `${e}.with(sum: ${e}.sum + 1)`,
    };
    return (this.r.chance(0.6) ? less : more)[p.ty] ?? e;
  }

  /** A step that goes over a whole place by itself. */
  private sweep(): string {
    const p = this.r.one(this.maps());
    const name = this.fresh(`sweep_${p.name}_`);
    const [over, key, one] = this.pick<[string, string, string]>(
      [1, () => ["keys", "one", `${p.name}[one]`]],
      [2, () => ["entries", "one.key", "one.value"]],
      p.ty === "Bill" && [3, () => ["values", "one.id", "one"]],
    );
    this.rule(name, `rule ${name}() = { for one in ${p.name}.${over} { ${p.name}[${key}] = ${this.other(p, one)}; } }`);
    return `${name}()`;
  }

  /** Each entry of a place: by its key, by the pair of both, or by what stands there. */
  private overAll(): Stmt[] {
    const p = this.r.one(this.maps());
    const [set, grow, it] = [`put_${p.name}`, `grow_${p.name}`, this.fresh("one")];
    this.rule(set, `rule ${set}(order: No, to: ${p.ty}) = { ${this.at(p)} = to; }`);
    this.rule(grow, `rule ${grow}(order: No) = { ${this.at(p)} = ${this.grown(p)}; }`);
    const [over, step] = this.pick<[string, string]>(
      [2, () => ["keys", `${set}(${it}, to: ${this.other(p, `${p.name}[${it}]`)});`]],
      [1, () => ["keys", `${grow}(${it});`]],
      [3, () => ["entries", `${set}(${it}.key, to: ${this.other(p, `${it}.value`)});`]],
      p.ty === "Bill" && [3, () => ["values", `${set}(${it}.id, to: ${this.other(p, it)});`]],
    );
    const asks = { head: `http.call(at, body: "each${++this.calls} {order}", inside: true);` };
    return [{ head: `for ${it} in ${p.name}.${over}`, body: [{ head: step }] }, ...(this.r.chance(0.5) ? [asks] : [])];
  }

  /** A `match` whose arms do something by a stage. */
  private byStage(env: Env, before: Stmt[], inner: () => Env): Stmt[] {
    const on = this.value("Stage", env, before, 1);
    const out: Stmt[] = [{ head: this.r.one(["return;", "fail Gone;"]) }];
    const other = this.r.chance(0.5) ? out : this.block(inner());
    return [
      ...before,
      {
        head: `match ${on}`,
        body: [
          { head: `${this.r.one(["New", "Taken"])} =>`, body: this.block(inner()) },
          { head: "_ =>", body: other },
        ],
      },
    ];
  }

  /** Somebody is asked for no more than an answer, which is well here: whatever hangs on it is done. */
  private looking(inner: () => Env): Stmt[] {
    const x = this.fresh("found");
    const asks = { head: `let ${x} = http.call(at, method: http.Get, inside: true);` };
    return [asks, { head: `if ${x}.ok()`, body: this.block(inner()) }];
  }

  /** Two calls at a time, or one and a step that has a key or none. */
  private besideEachOther(env: Env): Stmt[] {
    const before: Stmt[] = [];
    const call = this.call(env, before);
    const other = this.r.chance(0.5) ? this.call(env, before) : this.booking(env, before);
    // Each branch is one call.
    const isOne = (x: string) => !x.startsWith("(") && !x.startsWith("match ");
    if (!isOne(call) || !isOne(other)) return [...before, ...this.asking(env)];
    return [...before, { head: `all(${call}, ${other});` }];
  }

  /** The same as a `match` whose one arm goes home. */
  private found(env: Env, inner: (item?: string, vars?: Env["vars"]) => Env): Stmt[] {
    const p = this.r.one(this.maps());
    const v = this.fresh("v");
    const body = this.block(inner(env.item, [...env.vars, { name: v, ty: p.ty }]));
    const out = this.r.one(["return;", "fail Gone;"]);
    return [
      {
        head: `match ${p.name}.get(order)`,
        body: [
          { head: `Some(${v}) =>`, body },
          { head: "none =>", body: [{ head: out }] },
        ],
      },
    ];
  }

  private asking(env: Env): Stmt[] {
    const before: Stmt[] = [];
    const call = this.call(env, before);
    const isAskedOnce = call.startsWith("http.call(");
    if (isAskedOnce && this.r.chance(0.8)) return [...before, { head: `${call};` }];
    if (isAskedOnce && this.r.chance(0.2)) return [...before, { head: `race(${call}, timeout(1s)) else fail Unreachable;` }];
    const x = this.fresh("reply");
    return [
      ...before,
      { head: `let ${x} = ${call}${call.startsWith("match ") ? "" : ";"}` },
      { head: `if ${this.r.chance(0.7) ? `not ${x}.ok()` : `${x}.status >= 300`}`, body: [{ head: "fail Unreachable;" }] },
    ];
  }

  private loop(env: Env, inner: (item: string) => Env): Stmt[] {
    const before: Stmt[] = [];
    const i = this.fresh("item");
    const over = this.pick(
      [2, () => "1..=2"],
      this.of("Int").length > 0 && [2, () => `${this.value("Int", env, before, 1)}..<3`],
      this.of("List[Int]").length > 0 && [4, () => this.value("List[Int]", env, before, 1)],
    );
    return [...before, { head: `for ${i} in ${over}`, body: this.block(inner(i)) }];
  }

  /** A task of its own that `settle` calls, or starts and does not wait for. */
  private part(env: Env): Stmt[] {
    const before: Stmt[] = [];
    const name = `part${this.tasks.length + 1}`;
    const { ty } = this.r.one(this.places);
    const given = this.value(ty, env, before, 1);
    const RETRIED = "@retry(3, backoff: 10ms, on: Unreachable)";
    const notes = this.r.weighted([
      [3, []],
      [1, ["@idempotent(order)"]],
      [1, [RETRIED, "@idempotent(order)"]],
    ]);
    const asked = this.r.chance(0.1) ? [this.guard().trimEnd()] : [];
    const task: Task = { name, notes: [...asked, ...notes], params: `given: ${ty}, `, body: [] };
    this.tasks.push(task);
    const own: Env = { vars: [{ name: "given", ty }], depth: 1 };
    // What is tried again asks somebody.
    task.body = [...this.block(own), ...(notes.includes(RETRIED) ? this.asking(own) : this.block(own))];
    const starts = notes.length > 0 && this.r.chance(0.4) ? ".start" : "";
    const call = `${name}${starts}(order, given: ${given}, at: at)`;
    if (starts === "" && this.r.chance(0.2)) {
      const fails = { head: "Err(_) =>", body: [{ head: "fail Unreachable;" }] };
      return [
        ...before,
        {
          head: `match try_call(${call})`,
          body: [{ head: "Ok(_) =>", body: this.block({ ...env, vars: [...env.vars], depth: 2 }) }, fails],
        },
      ];
    }
    return [...before, { head: `${call};` }];
  }

  private block(env: Env): Stmt[] {
    return this.r.many(1, 2, () => this.statement(env)).flat();
  }

  shop(): Shop {
    const { r } = this;
    const given = r.chance(0.2) ? r.one(this.places) : undefined;
    const top: Env = { vars: given === undefined ? [] : [{ name: "given", ty: given.ty }], depth: 0 };
    const body = r.many(2, 6, () => this.statement(top)).flat();
    // What fails at the end fails when all is booked. Every task asks somebody.
    if (r.chance(0.6) || this.calls === 0 || !body.some((s) => s.head.includes("http.call("))) body.push(...this.asking(top));
    if (r.chance(0.2)) body.push({ head: "note(order);" });
    const isKeyed = r.chance(0.6);
    const notes = [
      ...(!isKeyed || r.chance(0.75) ? [`@retry(${r.int(2, 4)}, backoff: 10ms, on: Unreachable)`] : []),
      ...(isKeyed ? ["@idempotent(order)"] : []),
    ];
    if (r.chance(0.12)) notes.unshift(this.guard().trimEnd());
    this.tasks.push({ name: "settle", notes, params: given === undefined ? "" : `given: ${given.ty}, `, body });
    return {
      decls: this.decls,
      places: this.places.map((p) => p.name),
      given: given === undefined ? "" : `given: ${this.now(given)}, `,
      tasks: this.tasks,
    };
  }
}

export const draw = (r: Rng): Shop => new Drawing(r).shop();

const lines = (body: Stmt[], pad = "  "): string[] =>
  body.flatMap((s) => {
    if (s.body === undefined) return [`${pad}${s.head}`];
    const other = s.other === undefined ? [] : [`${pad}} else {`, ...lines(s.other, `${pad}  `)];
    return [`${pad}${s.head} {`, ...lines(s.body, `${pad}  `), ...other, `${pad}}`];
  });

const taskText = (t: Task, fails: string): string =>
  `${t.notes.map((n) => `${n}\n`).join("")}@fails(${fails})\ntask ${t.name}(order: No, ${t.params}at: Url) = {\n${lines(t.body).join("\n")}\n}`;

/** The shop as a program: `begin` puts something to its places, and `pay` starts the task. */
export function textOf(shop: Shop): string {
  const places = shop.places;
  const commands = [
    `@on(cli("begin"))\n@uses(${places.map((p) => `${p}.write`).join(", ")})\npub rule begin(order: No, n: Int) = { ${places.map((p) => BEGIN[p]).join(" ")} }`,
    `@on(cli("pay"))\n@uses(${shop.given === "" ? "" : `${places.filter((p) => new RegExp(`\\b${p}\\b`).test(shop.given.slice("given:".length))).join(", ")}.read`})\n@fails(KeyReused)\npub rule pay(order: No, at: Url) = { settle.start(order, ${shop.given}at: at); }`,
  ];
  const all = new Map(shop.decls);
  // A task is written behind those that it calls, whose failures are its own; not those of one that it only starts.
  const needy: string[] = [];
  for (const t of shop.tasks) {
    const body = lines(t.body).join("\n");
    const isNeedy =
      /else Gone/.test(t.notes.join(" ")) || /fail Gone|\b(need|guarded)_/.test(body) || needy.some((name) => body.includes(`${name}(`));
    if (isNeedy) needy.push(t.name);
    all.set(t.name, taskText(t, isNeedy ? "Unreachable, Gone" : "Unreachable"));
  }
  // What nothing names is left out, and so is what only that names. Whoever hears an event is named by the event.
  const kept = new Set<string>();
  const follow = (text: string): void => {
    for (const [word] of text.matchAll(/\w+/g)) {
      const of = all.get(word);
      if (of === undefined || kept.has(word)) continue;
      kept.add(word);
      follow(of);
      if (word.startsWith("grown_")) follow(word.replace("grown_", "on_"));
    }
  };
  follow(commands.join(" "));
  follow("paid");
  const parts = [
    `use cli;\nuse errors;\nuse http;${shop.tasks.some((t) => taskText(t, "").includes("run.key")) ? "\nuse jobs;" : ""}`,
    '@bin("shop")\n@store(file(".shop.json"))\n@target(bun)\napp Shop(rules: [pay, begin]);',
    "type No = 1..=1_000_000;",
    ...[...all].filter(([name]) => kept.has(name)).map(([, text]) => text),
    ...commands,
  ];
  return `${parts.join("\n\n")}\n`;
}

/** The same shop with one thing less: a statement, the block around some, or a note that is not the last of `settle`. */
export function* less(shop: Shop): Generator<Shop> {
  for (const [t, task] of shop.tasks.entries()) {
    const put = (of: Partial<Task>): Shop => ({ ...shop, tasks: shop.tasks.with(t, { ...task, ...of }) });
    for (const body of shorter(task.body)) yield put({ body });
    if (task.name !== "settle" || task.notes.length > 1)
      for (const n of task.notes.keys()) yield put({ notes: task.notes.toSpliced(n, 1) });
  }
}

function* shorter(body: Stmt[]): Generator<Stmt[]> {
  for (const [i, s] of body.entries()) {
    yield body.toSpliced(i, 1);
    if (s.body === undefined) continue;
    yield body.toSpliced(i, 1, ...s.body);
    for (const inner of shorter(s.body)) yield body.with(i, { ...s, body: inner });
    if (s.other === undefined) continue;
    yield body.toSpliced(i, 1, ...s.other);
    yield body.with(i, { head: s.head, body: s.body });
    for (const other of shorter(s.other)) yield body.with(i, { ...s, other });
  }
}

/** How often `settle` is tried, a task without `@retry` once. */
export const triesOf = (shop: Shop): number =>
  Math.max(1, ...shop.tasks.flatMap((t) => t.notes.filter((n) => RETRY.test(n)).map((n) => Number(/\d+/.exec(n)?.[0]))));
