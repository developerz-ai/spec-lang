// Blocks: statements that bind, write, choose, repeat and fail.
import { type Exprs, SAYS, type Scope, type Var } from "./expr.ts";
import type { Rng } from "./rng.ts";
import { list, type Node, render } from "./tree.ts";
import type { Ty } from "./types.ts";
import * as T from "./types.ts";

export class Body {
  constructor(
    private readonly r: Rng,
    private readonly x: Exprs,
  ) {}

  /** A block that gives a `t`; without one it gives nothing. */
  block(t: Ty | undefined, s: Scope): Node {
    const scope = { ...s, vars: [...s.vars], gives: t };
    const stmts = this.stmts(scope, this.r.int(1, 5));
    return ["{\n", stmts, t === undefined ? "" : ["\nreturn ", this.x.val(t, scope), ";"], "\n}"];
  }

  /** Statements; what they name is in `scope` behind them. `nest` counts the blocks around them. */
  private stmts(scope: Scope, most: number, nest = 0): Node {
    return list(
      "stmt",
      "\n",
      this.r.many(1, most, () => this.stmt(scope, nest)),
    );
  }

  private stmt(s: Scope, nest: number): Node {
    const { r, x } = this;
    const { world } = x;
    const flat = { ...s, deep: Math.min(s.deep, 3) };
    const places = [...s.vars.filter((v) => v.place), ...(s.may.write ? world.states : [])];
    const inner = (vars: Var[] = []): Node => [
      "{\n",
      this.stmts({ ...s, vars: [...s.vars, ...vars], deep: Math.min(s.deep, 2) }, 2, nest + 1),
      "\n}",
    ];
    const choices: [number, () => Node][] = [[4, () => this.bound(s, flat)]];
    if (places.length > 0) choices.push([8, () => this.write(r.one(places), flat)]);
    if (places.length > 0 && s.may.write) choices.push([3, () => this.kept(r.one(places), flat)]);
    const many = places.filter((p) => ["List", "Set", "Map"].includes(p.ty.k));
    if (many.length > 0 && s.may.write && nest < 2) choices.push([2, () => this.over(r.one(many), flat)]);
    if (nest < 2)
      choices.push(
        [2, () => ["if ", x.val(T.BOOL, flat), " ", inner(), list("else", "", r.chance(0.5) ? [[" else ", inner()]] : [])]],
        [2, () => x.match(T.INT, flat, inner)],
        [
          2,
          () => {
            const [name, ty] = [x.fresh("m"), x.any()];
            return [`for ${name} in `, x.syn(T.listOf(ty), { ...flat, deep: 1 }), ".take(3) ", inner([{ name, ty }])];
          },
        ],
        [
          1,
          () => {
            const name = x.fresh("m");
            return [`for ${name} in ${r.int(-1, 1)}..<${r.int(0, 4)} `, inner([{ name, ty: T.INT }])];
          },
        ],
        [
          1,
          () => {
            const name = x.fresh("w");
            const first = [`var ${name} = 0;\nwhile ${name} < ${r.int(1, 3)} {\n${name} = ${name} + 1;\nif `];
            return [
              first,
              x.val(T.BOOL, { ...flat, vars: [...s.vars, { name, ty: T.INT }], deep: 1 }),
              " ",
              inner([{ name, ty: T.INT }]),
              "\n}",
            ];
          },
        ],
      );
    const { gives } = s;
    if (gives !== undefined && nest > 0)
      choices.push([1, () => ["if ", x.val(T.BOOL, flat), " { return ", x.val(gives, { ...flat, deep: 1 }), "; }"]]);
    if (s.may.fail) choices.push([1, () => ["if ", x.val(T.BOOL, flat), " { fail ", this.error(flat), "; }"]]);
    if (s.may.write && world.lent.length > 0) choices.push([5, () => this.lends(places, flat) ?? this.bound(s, flat)]);
    if (s.may.write) choices.push([1, () => this.drawn(s)]);
    if (s.may.write && nest < 2) choices.push([2, () => this.writer(s, nest)]);
    const rules = world.rules.filter((f) => s.may.emit || !f.emits);
    if (s.may.write && rules.length > 0) choices.push([4, () => [x.call(r.one(rules), { ...s, deep: 2 }), ";"]]);
    if (s.may.write && world.sends.length > 0) choices.push([4, () => [x.call(r.one(world.sends), { ...s, deep: 2 }), ";"]]);
    if (s.may.emit && world.events.length > 0)
      choices.push([
        5,
        () => {
          const e = r.one(world.events);
          return x.call({ ...e, name: `${e.name}.emit` }, { ...s, deep: 2 });
        },
      ]);
    const made = r.weighted(choices)();
    return Array.isArray(made) && /\.emit\($/.test(String(made[0])) ? [made, ";"] : made;
  }

  /** A place, or a part of one, lent to a rule that writes it. What it is afterwards is told, also where the rule failed. */
  private lends(places: Var[], s: Scope): Node | undefined {
    const { r, x } = this;
    const all = places.flatMap((p) => this.parts(p, 3).map((part) => ({ ...part, root: p.name })));
    const some = x.world.lent.flatMap((f) => all.filter((part) => part.ty.name === f.params[0]?.ty.name).map((part) => ({ f, part })));
    if (some.length === 0) return undefined;
    const { f, part } = r.one(some);
    const call: Node = [
      `${f.name}(`,
      x.args(f.params, (p) => (p === f.params[0] ? `mut ${part.name}` : x.val(p.ty, { ...s, deep: 1 }))),
      ")",
    ];
    const got = x.fresh("g");
    const caught: Node = r.chance(0.5) ? ["try_call(", call, ")"] : [call, " else ", T.literal(f.result, r, 1)];
    return r.chance(0.2) ? [call, ";"] : [`let ${got} = `, caught, `;\ntold.push("{${got}} {${part.root}}");`];
  }

  /** A place and those inside of it. An item of a list or an entry of a map may not be there. */
  private parts(p: Var, deep: number): Var[] {
    const { r } = this;
    const { name, ty } = p;
    const inside = (): Var[] => {
      if (ty.k === "record") return ty.fields.map((f) => ({ name: `${name}.${f.name}`, ty: f.ty }));
      if (ty.k === "Array") return [{ name: `${name}[${r.int(0, ty.size - 1)}]`, ty: ty.of }];
      if (ty.k === "List") return [{ name: `${name}[${r.int(0, 1)}]`, ty: ty.of }];
      if (ty.k === "Map") return [{ name: `${name}[${render(T.literal(ty.key, r, 1))}]`, ty: ty.of }];
      return [];
    };
    return [p, ...(deep === 0 ? [] : inside().flatMap((part) => this.parts(part, deep - 1)))];
  }

  /** A local function that writes a state each time it is called, and calls of it in the statements that come. */
  private writer(s: Scope, nest: number): Node {
    const { r, x } = this;
    const { world } = x;
    const [name, one, from, to] = [x.fresh("v"), x.fresh("h"), x.any(), x.any()];
    // It is kept, so it reads no `var` around it; what it writes may be what the statement that calls it reads.
    const vars = [...s.vars.filter((v) => !v.place), { name: one, ty: from }];
    const inside: Scope = { vars, calls: s.calls, deep: 1, may: { ...s.may, emit: false }, it: false, gives: to };
    const more = r.chance(0.5) ? [this.stmts(inside, 3, nest + 1)] : [];
    const writes = [...more, ...r.many(1, 2, () => this.write(r.one(world.states), inside))];
    const call = { name, from, to };
    s.calls = [...(s.calls ?? []), call];
    const arg = () => x.val(from, { ...s, deep: 1 });
    const again: Node = r.chance(0.8) ? ["\n", this.calledBy(name, from, to, arg)] : "";
    return [`let ${name} = ${one} => {\n`, list("stmt", "\n", writes), "\nreturn ", x.syn(to, inside), ";\n};", again];
  }

  /** Statements that write `to` only where `solved` holds of `one`: there, in a loop, or by a function that is kept. */
  behind(solved: (of: string) => string, one: Var, to: Var, s: Scope): Node {
    const { r, x } = this;
    const flat: Scope = { ...s, vars: [...s.vars], deep: 1 };
    // Another value than it begins with, so that the claim is false; or whatever a rule it is lent to or a write comes to.
    const writes = (s: Scope): Node => {
      const other = Array.from({ length: 9 }, () => T.literal(to.ty, r)).find((v) => render(v) !== to.first);
      if (other !== undefined && r.chance(0.6)) return [`${to.name} = `, other, ";"];
      return (r.chance(0.4) ? this.lends([to], s) : undefined) ?? this.write(to, s);
    };
    const way = r.int(0, 3);
    if (way === 0) return [`if ${solved(one.name)} {\n`, this.stmts(flat, 2, 1), "\n", writes(flat), "\n}"];
    if (way === 1) {
      const m = x.fresh("m");
      const inside: Scope = { ...flat, vars: [...s.vars, { name: m, ty: T.INT }] };
      return [`for ${m} in 0..<${r.int(1, 3)} {\nif ${solved(one.name)} {\n`, writes(inside), "\n}\n}"];
    }
    // The function asks for itself, or whoever calls it does.
    const asks = way === 2;
    const [name, h, gives] = [x.fresh("v"), x.fresh("h"), x.any()];
    const from = asks ? one.ty : x.any();
    const inside: Scope = { ...flat, vars: [...s.vars, { name: h, ty: from }] };
    const [write, back] = [writes(inside), x.syn(gives, inside)];
    const body: Node = asks ? [`if ${solved(`${SAYS}[${from.name}](${h})`)} {\n`, write, "\n}"] : write;
    const calls = this.calledBy(name, from, gives, () => (asks ? one.name : x.val(from, flat)));
    const made: Node = [`let ${name} = ${h} => {\n`, body, "\nreturn ", back, ";\n};\n"];
    return asks ? [made, calls] : [made, `if ${solved(one.name)} {\n`, calls, "\n}"];
  }

  /** Calls of a function value: by itself, in a loop, by what the library does to a list, by a function it is handed to, by the condition of a loop. */
  private calledBy(name: string, from: Ty, to: Ty, arg: () => Node): Node {
    const { r, x } = this;
    const [a, b, m, n] = [x.fresh("v"), x.fresh("v"), x.fresh("m"), x.fresh("h")];
    const many = (): Node => [`(says[List[${from.name}]]([`, list("arg", ", ", r.many(1, 3, arg)), "]))"];
    const tells = `\ntold.push("{${a}}");`;
    return r.one<() => Node>([
      () => [`let ${a} = ${name}(`, arg(), `);\nlet ${b} = ${name}(`, arg(), `);\ntold.push("{${a}} {${b}}");`],
      () => [`for ${m} in `, many(), ` {\nlet ${a} = ${name}(${m});${tells}\n}`],
      () => [`let ${a} = `, many(), `.map(${name});${tells}`],
      () => [`let ${a} = `, many(), `.map(${n} => ${name}(${n}));${tells}`],
      () => [`let ${a} = `, many(), `.filter(${n} => ${name}(${n}) == ${render(T.literal(to, r, 1))}).size;${tells}`],
      () => [
        `let ${a} = `,
        many(),
        `.fold(0, (${m}, ${n}) => if ${name}(${n}) == ${render(T.literal(to, r, 1))} then ${m} else ${m} + 1);${tells}`,
      ],
      () => [`let ${a} = lends(`, arg(), `, ${name});${tells}`],
      () => [
        `var ${m} = 0;\nwhile ${name}(`,
        arg(),
        `) == ${render(T.literal(to, r, 1))} and ${m} < 2 { ${m} = ${m} + 1; }\ntold.push("{${m}}");`,
      ],
    ])();
  }

  /** What the machine draws: a number, or an id that nobody has. */
  private drawn(s: Scope): Node {
    const { r, x } = this;
    const [name, ids] = [x.fresh("v"), x.world.types.filter((t) => t.k === "Id" && t.name.startsWith("Id["))];
    const ty = ids.length > 0 && r.chance(0.5) ? r.one(ids) : T.INT;
    s.vars.push({ name, ty });
    const lo = r.int(-3, 3);
    return `let ${name}: ${ty.name} = ${ty.k === "Id" ? "Id.fresh()" : `random.int(${lo}..=${lo + r.int(0, 9)})`};`;
  }

  /** A failure; `Held` has data. */
  private error(s: Scope): Node {
    const { r, x } = this;
    return r.chance(0.3) ? ["Held(", x.val(T.INT, { ...s, deep: 1 }), ")"] : r.one(x.world.errors);
  }

  private bound(s: Scope, flat: Scope): Node {
    const { r, x } = this;
    const [name, ty, place] = [x.fresh("v"), x.any(), r.chance(0.6)];
    const of: Node = r.chance(0.2)
      ? [`: ${ty.name} = `, x.match(ty, flat, (vars) => [x.val(ty, { ...flat, vars: [...s.vars, ...vars], deep: 1 }), ";"])]
      : [r.chance(0.5) ? [`: ${ty.name} = `, x.val(ty, flat)] : [" = ", x.syn(ty, flat)], ";"];
    s.vars.push({ name, ty, place });
    return [place ? "var " : "let ", name, of];
  }

  /** What a place or a part of it was, told after it was written over: it stays what it was. */
  private kept(p: Var, s: Scope): Node {
    const { r, x } = this;
    const { ty, name } = p;
    const goes = r.chance(0.8);
    if (goes && ty.k === "record" && ty.fields.length > 0) {
      const f = r.one(ty.fields);
      return this.kept({ name: `${name}.${f.name}`, ty: f.ty }, s);
    }
    if (goes && ty.k === "Array") return this.kept({ name: `${name}[${r.int(0, ty.size - 1)}]`, ty: ty.of }, s);
    if (goes && ty.k === "List") return [`if ${name}.size > 0 { `, this.kept({ name: `${name}[0]`, ty: ty.of }, s), " }"];
    if (goes && ty.k === "Map") {
      const k = x.fresh("m");
      const vars = [...s.vars, { name: k, ty: ty.key }];
      return [`for ${k} in ${name}.keys.take(2) { `, this.kept({ name: `${name}[${k}]`, ty: ty.of }, { ...s, vars }), " }"];
    }
    const was = x.fresh("v");
    const over = this.write(p, { ...s, vars: [...s.vars, { name: was, ty }] });
    return [`let ${was} = ${name};\n`, over, `\ntold.push("{${was}} {${name}}");`];
  }

  /** A loop over what a place was when it began, whatever its body writes to the place. */
  private over(p: Var, s: Scope): Node {
    const { ty, name } = p;
    const one = this.x.fresh("m");
    const of = ty.k === "Map" ? ty.key : ty.k === "List" || ty.k === "Set" ? ty.of : T.INT;
    const write = this.write(p, { ...s, vars: [...s.vars, { name: one, ty: of }] });
    const from = ty.k === "Map" ? `${name}.keys` : name;
    return [`if ${name}.size < 4 {\nfor ${one} in ${from} {\n`, write, `\ntold.push("{${one}} {${name}}");\n}\n}`];
  }

  /** A write to a place, or to a part of it. */
  private write(p: Var, s: Scope): Node {
    const { r, x } = this;
    const { ty, name } = p;
    const v = (t: Ty) => x.val(t, s);
    const another = (): Node => {
      let now = v(ty);
      for (let i = 0; i < 9 && render(now) === name; i++) now = v(ty);
      return now;
    };
    // A write that reads its own place replaces no other that nobody has read.
    const choices: [number, () => Node][] = [[1, () => [`${name} = (if `, x.val(T.BOOL, s), " then ", another(), ` else ${name});`]]];
    if (ty.k === "List") {
      choices.push([4, () => [`${name}.push(`, v(ty.of), ");"]]);
      choices.push([1, () => [`${name}.insert(0, `, v(ty.of), ");"]]);
      choices.push([1, () => [`if ${name}.size > 1 { ${name}.remove(`, r.one(["0", "1"]), "); }"]]);
      choices.push([2, () => [`if ${name}.size > 0 { ${name}[0] = `, v(ty.of), "; }"]]);
    }
    if (ty.k === "Array") {
      const at = `${name}[${r.int(0, ty.size - 1)}]`;
      choices.push([5, () => (r.chance(0.5) ? [`${at} = `, v(ty.of), ";"] : this.write({ name: at, ty: ty.of }, s))]);
    }
    if (ty.k === "Set") {
      choices.push([3, () => [`${name}.insert(`, v(ty.of), ");"]]);
      choices.push([2, () => [`${name}.remove(`, v(ty.of), ");"]]);
    }
    if (ty.k === "Map") {
      const { key, of } = ty;
      choices.push([5, () => [`${name}[`, v(key), "] = ", v(of), ";"]]);
      choices.push([2, () => [`${name}.remove(`, v(key), ");"]]);
      if (of.k === "record" || of.k === "List" || of.k === "Map")
        choices.push([
          5,
          () => {
            const k = x.fresh("m");
            return [
              `for ${k} in ${name}.keys.take(2) { `,
              this.write({ name: `${name}[${k}]`, ty: of }, { ...s, vars: [...s.vars, { name: k, ty: key }] }),
              " }",
            ];
          },
        ]);
    }
    if (ty.k === "record" && ty.fields.length > 0) {
      const f = r.one(ty.fields);
      choices.push([4, () => this.write({ name: `${name}.${f.name}`, ty: f.ty }, s)]);
    }
    return r.weighted(choices)();
  }
}
