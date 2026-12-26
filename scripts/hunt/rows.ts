// Rows that are somebody's. `@tenant` says it of a record and `@access` of the state that holds them; rules are called by
// one of these, a flow says which moves a row makes and for whom, and laws ask of runs what the checker has promised.
import type { Body } from "./body.ts";
import type { Exprs, Fn, May, Scope, Var } from "./expr.ts";
import type { Rng } from "./rng.ts";
import { list, type Node } from "./tree.ts";
import type { Ty } from "./types.ts";
import * as T from "./types.ts";

/** How a law is called that holds of every program the checker takes, behind its own name. */
export const HOLDS = "_holds";

/** How the test is called that calls a `fn` for somebody who reads a part of the rows, behind the name of the `fn`: that has
 *  one claim, which may be false of the part. */
export const PART = "_part";

/** What the parts of a program are made with; `head`: what stands right before `fn` or `rule`. */
export type Kit = { r: Rng; x: Exprs; body: Body; decl: (...of: Node[]) => void; head: () => Node };

/** What the rest of a program may use of these rows. */
export type Known = { types: Ty[]; states: Var[]; fns: Fn[]; rules: Fn[] };
/** One that reads the rows or writes them. */
const known = (name: string, params: T.Field[], result: Ty, fails = false): Fn => ({ name, params, result, fails, reads: true });

const written = (params: T.Field[]): Node[] => params.map((p): Node => [", ", `${p.name}: ${p.ty.name}`]);
/** What a rule about one row may do: what else there is, is nobody's. */
const OWN: May = { read: false, write: false, fail: true, emit: false };

/** The fields of a row that a program draws. */
function drawn({ r, x }: Kit): T.Field[] {
  return r.many(1, 3, () => {
    const ty = x.any();
    return { name: x.fresh("c"), ty, start: T.literal(ty, r, 1) };
  });
}

const params = ({ r, x }: Kit, most: number): T.Field[] => r.many(0, most, () => ({ name: x.fresh("n"), ty: x.any() }));

/** A block over the parameters and the parts of a row, which are places. */
function over({ body, x }: Kit, given: T.Field[], row: string, fields: T.Field[]): [Ty, Node] {
  const places = fields.map((f): Var => ({ name: `${row}.${f.name}`, ty: f.ty, place: true }));
  const scope: Scope = { vars: [...given.map(({ name, ty }) => ({ name, ty })), ...places], deep: 2, may: OWN, it: false };
  const result = x.any();
  return [result, body.block(result, scope)];
}

const literals = ({ r }: Kit, fields: T.Field[]): Node[] => fields.map((p): Node => [`, ${p.name}: `, T.literal(p.ty, r, 1)]);

/** Rows of several tenants, and a flow over what stage each is in. Two histories that look the same to one give it one answer. */
export function tenants(kit: Kit): Known {
  const { r, x, decl } = kit;
  const [org, stage, row, rows] = [x.fresh("R"), x.fresh("S"), x.fresh("P"), x.fresh("s")];
  const [of, at, one, who, id] = [x.fresh("c"), x.fresh("c"), x.fresh("n"), x.fresh("n"), x.fresh("n")];
  const [owns, holds, mine] = [x.fresh("f"), x.fresh("f"), x.fresh("f")];
  const stages = r.many(2, 4, () => x.fresh("V"));
  const fields = drawn(kit);
  decl(`type ${org} = 1..=3;`);
  decl(`type ${stage} = ${stages.join(" | ")};`);
  const parts = fields.map((f): Node => [`, ${f.name}: ${f.ty.name} = `, f.start ?? ""]);
  decl(`@tenant(${of})\ntype ${row}(${of}: ${org}, ${at}: ${stage} = ${stages[0]}`, parts, ");");
  // Whose the caller is stands in the call, or in a row of their own.
  const users = r.chance(0.4) ? { type: x.fresh("P"), of: x.fresh("c"), state: x.fresh("s"), no: x.fresh("R") } : undefined;
  if (users !== undefined) {
    decl(`type ${users.no} = 1..=4;`);
    decl(`type ${users.type}(${users.of}: ${org});`);
    decl(
      `state ${users.state}: Map[${users.no}, ${users.type}] = Map(1 -> ${users.type}(1), 2 -> ${users.type}(2), 3 -> ${users.type}(1));`,
    );
  }
  const caller = users?.no ?? org;
  const whose = (by: string): string => (users === undefined ? by : `${users.state}[${by}].${users.of}`);
  decl(`state ${rows}: Map[Id[${row}], ${row}];`);
  decl(`fn ${owns}(${who}: ${caller}, ${id}: Id[${row}]) -> Bool = ${rows}[${id}].${of} == ${whose(who)};`);
  decl(`fn ${holds}(${who}: ${caller}, ${one}: ${row}) -> Bool = ${one}.${of} == ${whose(who)};`);
  decl(`fn ${mine}(${who}: ${caller}) -> List[${row}] = ${rows}.values.filter(it.${of} == ${whose(who)});`);

  const add = x.fresh("r");
  const made = params(kit, 2);
  const sets = fields.flatMap((f): Node[] => {
    const same = made.find((p) => p.ty.name === f.ty.name);
    return same === undefined ? [] : [`, ${f.name}: ${same.name}`];
  });
  decl(
    `rule ${add}(by: ${caller}`,
    written(made),
    `) -> Id[${row}] = {\nlet ${id} = Id.fresh();\n${rows}[${id}] = ${row}(${whose("by")}`,
    sets,
    `);\nreturn ${id};\n}`,
  );
  const changes = r.many(1, 3, () => {
    const [name, given] = [x.fresh("r"), params(kit, 2)];
    const to = r.chance(0.6) ? r.one(stages) : undefined;
    const move = to === undefined ? "" : `${rows}[${id}].${at} = ${to};\n`;
    const [result, block] = over(kit, given, `${rows}[${id}]`, fields);
    const asks = r.one([`@access(${owns}(by, ${id}: ${id}))\n`, `@access(${owns}(by, ${id}: ${id}) else Gone)\n`]);
    decl(
      asks,
      kit.head(),
      `rule ${name}(by: ${caller}, ${id}: Id[${row}]`,
      written(given),
      `) -> ${result.name} = {\n${move}`,
      inner(block),
      "\n}",
    );
    return { name, given, to, result };
  });
  const looks = r.many(1, 2, () => {
    const [name, f, got] = [x.fresh("r"), r.one(fields), x.fresh("v")];
    const of: Scope = { vars: [{ name: got, ty: T.listOf(f.ty) }], deep: 2, may: OWN, it: false };
    const result = x.any();
    const said: Node = r.chance(0.3) ? got : x.val(result, of);
    const gives = said === got ? T.listOf(f.ty) : result;
    decl(`rule ${name}(by: ${caller}) -> ${gives.name} = {\nlet ${got} = ${mine}(by).map(it.${f.name});\nreturn `, said, ";\n}");
    return { name, result: gives };
  });
  // Each rule that moves a row has an edge there, or the flow would refuse it wherever it is called from.
  const moves = changes.flatMap(({ name, to }) => (to === undefined ? [] : [{ name, to }]));
  if (moves.length > 0 && r.chance(0.7)) {
    const edges = moves.flatMap(({ name, to }) =>
      r.many(1, stages.length, () => {
        const by = r.chance(0.5) ? `, by: ${holds}` : "";
        return { move: `${r.one(stages)} -> ${to}, via: ${name}`, by };
      }),
    );
    // A move is there once, and a deadline is no move: it is a step without a caller, whom the law below asks for.
    const once = new Map(edges.map(({ move, by }) => [move, `@edge(${move}${by})`]));
    decl([...once.values()].join("\n"), `\nflow ${x.fresh("L")}(at: ${row}.${at});`);
  }

  const all = [add, ...[...changes, ...looks].map((c) => c.name)];
  const [seen, law, o] = [x.fresh("Q"), x.fresh("l"), x.fresh("n")];
  decl(`type ${seen} = ${all.join(" | ")};`);
  const told = (run: string, what: string): string => `${run}.steps.filter(it.event.by == ${o}).map(it.${what})`;
  // Whose a caller is does not change, for no rule writes it.
  decl(
    `law ${law}${HOLDS}(a: Trace[${seen}], b: Trace[${seen}], ${o}: ${caller}) =\n`,
    `  ${told("a", "event")} == ${told("b", "event")} implies ${told("a", "reply")} == ${told("b", "reply")};`,
  );
  const change = r.one(changes);
  const any = change.given.map((p) => `, ${p.name}: _`).join("");
  decl(
    `law ${x.fresh("l")}${HOLDS}(t: Trace[${seen}], ${o}: ${caller}, ${id}: Id[${row}]) =\n`,
    `  t.steps.all(z => z.event.is(${change.name}(${o}, ${id}: ${id}${any})) and z.reply.is(Ok(_)) implies `,
    `z.before.${rows}[${id}].${of} == ${whose(o).replace(users?.state ?? "\n", `z.before.${users?.state}`)});`,
  );
  const [a, b] = [x.fresh("g"), x.fresh("g")];
  const steps = r.many(2, 5, (): Node => {
    const c = r.one(changes);
    const by = r.int(1, 3);
    if (r.chance(0.3)) return `let ${x.fresh("g")} = try_call(${r.one(looks).name}(${by}));`;
    return [`let ${x.fresh("g")} = try_call(${c.name}(${by}, ${id}: ${r.one([a, b])}`, literals(kit, c.given), "));"];
  });
  const first = (by: number): Node => [`${add}(${by}`, literals(kit, made), ")"];
  decl(`test ${x.fresh("t")} = {\nlet ${a} = `, first(1), `;\nlet ${b} = `, first(2), ";\n", list("stmt", "\n", steps), "\n}");

  // Only a test and a constant may write an id out.
  const ids = [1, 2].map((n) => {
    const name = x.fresh("a");
    decl(`const ${name}: Id[${row}] = Id(${n});`);
    return name;
  });
  const no = T.idOf(row, ids);
  const moment: Ty = { k: "sum", name: stage, variants: stages.map((name) => ({ name, fields: [] })) };
  const tenant: Ty = { k: "range", name: org, lo: 1, hi: 3 };
  const whoever: Ty = users === undefined ? tenant : { k: "range", name: caller, lo: 1, hi: 4 };
  const whole: Ty = { k: "record", name: row, ctor: row, fields: [{ name: of, ty: tenant }, { name: at, ty: moment }, ...fields] };
  const [by, asker, itself] = [
    { name: "by", ty: whoever },
    { name: who, ty: whoever },
    { name: id, ty: no },
  ];
  return {
    types: [tenant, moment, no, whole],
    states: [],
    fns: [
      known(owns, [asker, itself], T.BOOL, true),
      known(holds, [asker, { name: one, ty: whole }], T.BOOL),
      known(mine, [asker], T.listOf(whole)),
    ],
    rules: [
      known(add, [by, ...made], no, true),
      ...changes.map((c) => known(c.name, [by, itself, ...c.given], c.result, true)),
      ...looks.map((c) => known(c.name, [by], c.result, true)),
    ],
  };
}

/** At times a loop that stands before a guarded write: a run that has no steps left ends in it, and has broken nothing. */
function ahead({ r, x }: Kit): string {
  if (!r.chance(0.3)) return "";
  const [v, i, most] = [x.fresh("v"), x.fresh("m"), r.one([3, 40, 400])];
  const loop = r.one([`for ${i} in 0..<${most} { ${v} = ${v} + ${i}; }`, `while ${v} < ${most} { ${v} = ${v} + 1; }`]);
  return `var ${v}: Int = 0;\n${loop}\nif ${v} < 0 { fail Gone; }\n`;
}

/** The statements of a block without its braces. */
function inner(block: Node): Node {
  if (!Array.isArray(block)) throw new Error("no block");
  return block.slice(1, -1);
}

/** What a type may say of all its rows at once, and a number that is then 1 or more. The last holds of any part of them, too. */
const ABOUT_ALL = (rows: string, count: string): [string, string][] => [
  ["self.size >= 1", `${rows}.size`],
  ["1 in self", `(if 1 in ${rows} then 1 else 0)`],
  [`self.values.any(it.${count} >= 0)`, `${rows}.values.filter(it.${count} >= 0).size`],
  [`self.values.sum(1 + it.${count} * 0) >= 1`, `${rows}.values.sum(1 + it.${count} * 0)`],
  ["self.size <= 4", `5 - ${rows}.size`],
];

/** A `fn` over all the rows, with the one claim that is held against a part of them, and how it is called. */
type Reader = { name: string; call: string; params: T.Field[] | undefined };

/** Each way to such a claim. `number`: at least 1 by what the type of the rows says; `some`: the type of such numbers. */
function reader({ r, x, decl }: Kit, rows: string, where: string, number: string, count: string, some: string): Reader {
  const [name, takes, n, v] = [x.fresh("f"), x.fresh("f"), x.fresh("n"), x.fresh("v")];
  const given = r.chance(0.6) ? `${takes}(${number});` : `{\nlet ${v} = ${number};\nreturn ${takes}(${v});\n}`;
  const plain: Reader = { name, call: `${name}()`, params: [] };
  return r.one<() => Reader>([
    () => {
      decl(`@post(result >= 1)\nfn ${name}() -> Int = ${number};`);
      return plain;
    },
    () => {
      decl(`fn ${name}() -> ${some} = ${number};`);
      return plain;
    },
    () => {
      decl(`fn ${takes}(${n}: ${some}) -> Int = ${n};`);
      decl(`fn ${name}() -> Int = ${given}`);
      return plain;
    },
    () => {
      decl(`@pre(${n} >= 1)\nfn ${takes}(${n}: Int) -> Int = ${n};`);
      decl(`fn ${name}() -> Int = ${given}`);
      return plain;
    },
    // Another claim follows from this one, and is asked first.
    () => {
      decl(`@post(result >= 1)\nfn ${name}() -> Int = ${number};`);
      decl(`@post(result >= 1)\nfn ${takes}() -> Int = ${name}();`);
      return { ...plain, call: `${takes}()` };
    },
    // Of two states, one of which everybody reads.
    () => {
      const [held, other] = [x.fresh("C"), x.fresh("s")];
      decl(`type ${held} = List[Int] where self.size >= 1;`);
      decl(`state ${other}: ${held} = [${r.int(0, 9)}];`);
      decl(`@post(result >= 2)\nfn ${name}() -> Int = ${number} + ${other}.size;`);
      return plain;
    },
    () => {
      decl(`@post(result.size >= 1)\nfn ${name}[T](${n}: T) -> List[T] = if ${number} >= 1 then [${n}] else [];`);
      return { name, call: `${name}(${r.one(['"a"', "7", "[true]"])}).size`, params: undefined };
    },
    () => {
      // A default that names a parameter may read a state.
      const by = x.fresh("n");
      decl(`@post(result >= 1)\nfn ${name}(${by}: 0..=5, ${n}: Int = ${number} + ${by}) -> Int = ${n};`);
      return { name, call: `${name}(${r.int(0, 5)})`, params: undefined };
    },
    () => {
      decl(`@post(result >= 1)\nfn ${name}(${n}: 0..=5) -> Int = if ${n} == 0 then ${number} else ${name}(${n} - 1);`);
      return { name, call: `${name}(${r.int(0, 5)})`, params: [{ name: n, ty: T.rangeOf(0, 5) }] };
    },
    ...(where === "1 in self"
      ? [
          () => {
            decl(`fn ${name}() -> Int = ${rows}[1].${count} + 1;`);
            return plain;
          },
        ]
      : []),
  ])();
}

/** What reads all the rows of a state that guards them, each with one claim that follows from what its type says of them. */
function readers(kit: Kit, rows: string, [where, number]: [string, string], count: string, whoever: { name: string; of: Ty }): Known {
  const { r, x, decl } = kit;
  const some = x.fresh("C");
  decl(`type ${some} = Int where self >= 1;`);
  const all: Known = { types: [{ k: "claim", name: some, of: T.INT, some: ["1", "2", "700"] }], states: [], fns: [], rules: [] };
  const caller = [{ name: "by", ty: whoever.of }];
  const by = `by: ${whoever.of.name}`;
  const asked = (claim: string, asks: string) => decl(`test ${claim}${PART} = {\nlet ${x.fresh("g")} = ${asks}(${whoever.name});\n}`);
  for (let i = r.int(1, 3); i > 0; i--) {
    if (r.chance(0.15)) {
      // The caller has the claim itself.
      const own = x.fresh("f");
      decl(`@access(true)\n@post(result >= 1)\nfn ${own}(${by}) -> Int = ${number};`);
      asked(own, own);
      all.fns.push(known(own, caller, T.INT, true));
      continue;
    }
    const { name, call, params } = reader(kit, rows, where, number, count, some);
    const [between, asks, v] = [x.fresh("f"), x.fresh(r.chance(0.7) ? "f" : "r"), x.fresh("v")];
    // Whoever asks may stand a call further away, or ask of each item of a list.
    const body = r.weighted<() => string>([
      [4, () => call],
      [
        3,
        () => {
          decl(`fn ${between}() -> Int = ${call} + 1;`);
          return `${between}()`;
        },
      ],
      [1, () => `[1, 2].map(${v} => ${call} + ${v}).sum()`],
    ])();
    // What a note asks reads the rows of whoever calls, too.
    const [notes, gives] = r.weighted<[string, string]>([
      [6, ["@access(true)", body]],
      [1, [`@access(${call} >= 1)`, "1"]],
      [1, [`@access(true)\n@post(${call} >= 1)`, "1"]],
    ]);
    decl(`${notes}\n`, kit.head(), `${asks.startsWith("f") ? "fn" : "rule"} ${asks}(${by}) -> Int = ${gives};`);
    asked(name, asks);
    if (params !== undefined) all.fns.push(known(name, params, T.INT, true));
    (asks.startsWith("f") ? all.fns : all.rules).push(known(asks, caller, T.INT, true));
  }
  return all;
}

/**
 * Rows that a state guards: `@access(owner -> all, ..)`. Nobody writes the row of another, and a claim that no row changes is
 * broken by one call alone, whose arguments solve an equation.
 */
export function guarded(kit: Kit, met: string): Known {
  const { r, x, decl } = kit;
  const [person, row, rows, admins] = [x.fresh("S"), x.fresh("P"), x.fresh("s"), x.fresh("s")];
  const [owner, sees, who, one, id] = [x.fresh("c"), x.fresh("c"), x.fresh("n"), x.fresh("n"), x.fresh("n")];
  const [admin, shown] = [x.fresh("f"), x.fresh("f")];
  const people = r.many(2, 3, () => x.fresh("V"));
  const [me = "", other = ""] = people;
  const fields = drawn(kit);
  const count: T.Field = { name: x.fresh("c"), ty: T.INT };
  decl(`type ${person} = ${people.join(" | ")};`);
  const parts = fields.map((f): Node => [`, ${f.name}: ${f.ty.name} = `, f.start ?? ""]);
  decl(`type ${row}(${owner}: ${person}, ${count.name}: Int = 0, ${sees}: Set[${person}] = Set()`, parts, ");");
  decl(`state ${admins}: Set[${person}] = Set(${r.chance(0.5) ? other : ""});`);
  const more = [`, ${shown} -> read`, `, ${admin} -> ${r.one(["read", "remove", "(read, remove)"])}`].filter(() => r.chance(0.6));
  const all = r.chance(0.6) ? r.one(ABOUT_ALL(rows, count.name)) : undefined;
  const held = x.fresh("C");
  if (all !== undefined) decl(`type ${held} = Map[1..=4, ${row}] where ${all[0]};`);
  const starts = all === undefined ? `Map[1..=4, ${row}]` : `${held} = Map(1 -> ${row}(${me}))`;
  decl(`@access(${owner} -> all${more.join("")})\nstate ${rows}: ${starts};`);
  decl(`fn ${admin}(${who}: ${person}) -> Bool = ${who} in ${admins};`);
  decl(`fn ${shown}(${who}: ${person}, ${one}: ${row}) -> Bool = ${who} in ${one}.${sees};`);
  const caller: Ty = { k: "sum", name: person, variants: people.map((name) => ({ name, fields: [] })) };
  const around = all === undefined ? undefined : readers(kit, rows, all, count.name, { name: other, of: caller });
  const rule = (name: string, given: T.Field[], ...body: Node[]): void =>
    decl("@access(true)\n", kit.head(), `rule ${name}(by: ${person}, ${id}: 1..=4`, written(given), ")", ...body);
  const [add, drop, show] = [x.fresh("r"), x.fresh("r"), x.fresh("r")];
  rule(add, [], ` = {\n${ahead(kit)}${rows}[${id}] = ${row}(by);\n}`);
  // The first row stays where the type asks for one.
  rule(drop, [], ` = {\n${all === undefined ? "" : `if ${id} == 1 { fail Gone; }\n`}${rows}.remove(${id});\n}`);
  rule(show, [{ name: one, ty: caller }], ` = {\n${ahead(kit)}${rows}[${id}].${sees}.insert(${one});\n}`);
  const changes = r.many(1, 2, () => {
    const [name, given] = [x.fresh("r"), params(kit, 2)];
    const [result, block] = over(kit, given, `${rows}[${id}]`, fields);
    rule(name, given, ` -> ${result.name} = `, block);
    return { name, given, result };
  });
  const [rare, a, b] = [x.fresh("r"), { name: x.fresh("n"), ty: T.INT }, { name: x.fresh("n"), ty: T.INT }];
  const [by, times, size, meets] = [r.int(2, 9), r.int(2, 9), r.int(3, 900_000), r.int(3, 900_000)];
  const solved = `${a.name} * ${by} + (${meets * times - size * by}) == ${b.name} * ${times}`;
  const [target, value] = [`${rows}[${id}].${count.name}`, r.int(1, 9)];
  // By itself, or by a rule that names no caller and so writes for whoever calls it.
  const blank = x.fresh("r");
  if (r.chance(0.5)) decl(`rule ${blank}(${id}: 1..=4) = {\n${ahead(kit)}${target} = ${value};\n}`);
  else decl(`rule ${blank}(${id}: 1..=4) = {\n${target} = ${target} + ${value};\n}`);
  const write = r.one([`${target} = ${value};`, `${blank}(${id});`, `for ${x.fresh("m")} in 0..<2 { ${blank}(${id}); }`]);
  rule(rare, [a, b], ` = {\n${ahead(kit)}if ${solved} { ${write} }\n}`);
  const reads = x.fresh("f");
  const f = r.one(fields);
  decl("@access(true)\n", kit.head(), `fn ${reads}(by: ${person}) -> List[${f.ty.name}] = ${rows}.values.map(it.${f.name});`);

  const traced = [add, drop, show, rare, ...changes.map((c) => c.name)];
  const change = r.one<{ name: string; given: T.Field[] }>([{ name: rare, given: [a, b] }, ...changes]);
  const any = change.given.map((p) => `, ${p.name}: _`).join("");
  const was = `z.before.${rows}`;
  decl(
    `law ${x.fresh("l")}${HOLDS}(t: Trace[${traced.join(" | ")}], ${who}: ${person}, ${id}: 1..=4) =\n`,
    `  t.steps.all(z => z.event.is(${change.name}(${who}, ${id}: ${id}${any})) and ${id} in ${was} and ${was} != z.after.${rows} implies `,
    `${was}[${id}].${owner} == ${who});`,
  );
  const [never, first] = [x.fresh("l"), x.fresh("g")];
  decl(`law ${never}(t: Trace[${rare}]) = t.steps.all(z => z.after.${rows} == z.before.${rows});`);
  decl(
    `test ${never}${met} = {\n${add}(${me}, ${id}: 1);\nlet ${first} = ${rows};\n`,
    `let ${x.fresh("g")} = try_call(${rare}(${me}, ${id}: 1, ${a.name}: ${size}, ${b.name}: ${meets}));\nassert ${rows} == ${first};\n}`,
  );
  const steps = r.many(2, 5, (): Node => {
    const at = `${r.one(people)}, ${id}: ${r.int(1, 2)}`;
    const c = r.one(changes);
    return r.weighted<() => Node>([
      [3, () => [`let ${x.fresh("g")} = try_call(${c.name}(${at}`, literals(kit, c.given), "));"]],
      [1, () => `let ${x.fresh("g")} = try_call(${show}(${at}, ${one}: ${r.one(people)}));`],
      [1, () => `let ${x.fresh("g")} = try_call(${drop}(${at}));`],
      [1, () => `assert ${reads}(${r.one(people)}).size <= 4;`],
    ])();
  });
  const begins = `${add}(${me}, ${id}: 1);\n${add}(${other}, ${id}: 2);\n`;
  decl(`test ${x.fresh("t")} = {\n${begins}`, list("stmt", "\n", steps), "\n}");

  const [asker, no] = [
    { name: "by", ty: caller },
    { name: id, ty: T.rangeOf(1, 4) },
  ];
  const has: T.Field[] = [{ name: owner, ty: caller }, count, { name: sees, ty: T.setOf(caller) }, ...fields];
  const whole: Ty = { k: "record", name: row, ctor: row, fields: has };
  return {
    types: [caller, whole, ...(around?.types ?? [])],
    // One that has to hold something is written by its own rules alone: nearly every other write would break it.
    states: all === undefined ? [{ name: rows, ty: T.mapOf(no.ty, whole) }] : [],
    fns: [known(admin, [{ name: who, ty: caller }], T.BOOL), known(reads, [asker], T.listOf(f.ty)), ...(around?.fns ?? [])],
    rules: [
      ...[add, drop].map((name) => known(name, [asker, no], T.UNIT, true)),
      known(show, [asker, no, { name: one, ty: caller }], T.UNIT, true),
      ...changes.map((c) => known(c.name, [asker, no, ...c.given], c.result, true)),
      ...(around?.rules ?? []),
    ],
  };
}
