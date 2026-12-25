// Rows that are somebody's. `@tenant` says it of a record and `@access` of the state that holds them; rules are called by
// one of these, a flow says which moves a row makes and for whom, and laws ask of runs what the checker has promised.
import type { Body } from "./body.ts";
import type { Exprs, May, Scope, Var } from "./expr.ts";
import type { Rng } from "./rng.ts";
import { list, type Node } from "./tree.ts";
import type { Ty } from "./types.ts";
import * as T from "./types.ts";

/** How a law is called that holds of every program the checker takes, behind its own name. */
export const HOLDS = "_holds";

/** What the parts of a program are made with. */
export type Kit = { r: Rng; x: Exprs; body: Body; decl: (...of: Node[]) => void };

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
export function tenants(kit: Kit): void {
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
    decl(asks, `rule ${name}(by: ${caller}, ${id}: Id[${row}]`, written(given), `) -> ${result.name} = {\n${move}`, inner(block), "\n}");
    return { name, given, to };
  });
  const looks = r.many(1, 2, () => {
    const [name, f, got] = [x.fresh("r"), r.one(fields), x.fresh("v")];
    const of: Scope = { vars: [{ name: got, ty: T.listOf(f.ty) }], deep: 2, may: OWN, it: false };
    const result = x.any();
    const said: Node = r.chance(0.3) ? got : x.val(result, of);
    const gives = said === got ? T.listOf(f.ty) : result;
    decl(`rule ${name}(by: ${caller}) -> ${gives.name} = {\nlet ${got} = ${mine}(by).map(it.${f.name});\nreturn `, said, ";\n}");
    return name;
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

  const all = [add, ...changes.map((c) => c.name), ...looks];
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
    if (r.chance(0.3)) return `let ${x.fresh("g")} = try_call(${r.one(looks)}(${by}));`;
    return [`let ${x.fresh("g")} = try_call(${c.name}(${by}, ${id}: ${r.one([a, b])}`, literals(kit, c.given), "));"];
  });
  const first = (by: number): Node => [`${add}(${by}`, literals(kit, made), ")"];
  decl(`test ${x.fresh("t")} = {\nlet ${a} = `, first(1), `;\nlet ${b} = `, first(2), ";\n", list("stmt", "\n", steps), "\n}");
}

/** The statements of a block without its braces. */
function inner(block: Node): Node {
  if (!Array.isArray(block)) throw new Error("no block");
  return block.slice(1, -1);
}

/**
 * Rows that a state guards: `@access(owner -> all, ..)`. Nobody writes the row of another, and a claim that no row changes is
 * broken by one call alone, whose arguments solve an equation.
 */
export function guarded(kit: Kit, met: string): void {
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
  decl(`@access(${owner} -> all${more.join("")})\nstate ${rows}: Map[1..=4, ${row}];`);
  decl(`fn ${admin}(${who}: ${person}) -> Bool = ${who} in ${admins};`);
  decl(`fn ${shown}(${who}: ${person}, ${one}: ${row}) -> Bool = ${who} in ${one}.${sees};`);
  const rule = (name: string, given: T.Field[], ...body: Node[]): void =>
    decl(`@access(true)\nrule ${name}(by: ${person}, ${id}: 1..=4`, written(given), ")", ...body);
  const [add, drop, show] = [x.fresh("r"), x.fresh("r"), x.fresh("r")];
  rule(add, [], ` = {\n${rows}[${id}] = ${row}(by);\n}`);
  rule(drop, [], ` = {\n${rows}.remove(${id});\n}`);
  rule(show, [{ name: one, ty: { k: "Id", name: person, some: people } }], ` = {\n${rows}[${id}].${sees}.insert(${one});\n}`);
  const changes = r.many(1, 2, () => {
    const [name, given] = [x.fresh("r"), params(kit, 2)];
    const [result, block] = over(kit, given, `${rows}[${id}]`, fields);
    rule(name, given, ` -> ${result.name} = `, block);
    return { name, given };
  });
  const [rare, a, b] = [x.fresh("r"), { name: x.fresh("n"), ty: T.INT }, { name: x.fresh("n"), ty: T.INT }];
  const [by, times, size, meets] = [r.int(2, 9), r.int(2, 9), r.int(3, 900_000), r.int(3, 900_000)];
  const solved = `${a.name} * ${by} + (${meets * times - size * by}) == ${b.name} * ${times}`;
  const [target, value] = [`${rows}[${id}].${count.name}`, r.int(1, 9)];
  // By itself, or by a rule that names no caller and so writes for whoever calls it.
  const blank = x.fresh("r");
  if (r.chance(0.5)) decl(`rule ${blank}(${id}: 1..=4) = {\n${target} = ${value};\n}`);
  else decl(`rule ${blank}(${id}: 1..=4) = {\n${target} = ${target} + ${value};\n}`);
  const write = r.one([`${target} = ${value};`, `${blank}(${id});`, `for ${x.fresh("m")} in 0..<2 { ${blank}(${id}); }`]);
  rule(rare, [a, b], ` = {\nif ${solved} { ${write} }\n}`);
  const reads = x.fresh("f");
  const f = r.one(fields);
  decl(`@access(true)\nfn ${reads}(by: ${person}) -> List[${f.ty.name}] = ${rows}.values.map(it.${f.name});`);

  const traced = [add, drop, show, rare, ...changes.map((c) => c.name)];
  const change = r.one([{ name: rare, given: [a, b] }, ...changes]);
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
}
