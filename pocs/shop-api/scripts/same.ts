// One sequence of a few hundred requests, asked of the engine and of every server: each answer is the same, whoever gives
// it, also when the servers take turns on one store. And each is one that openapi.json has.
// Usage: bun scripts/same.ts [backend]...

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { asked } from "../../../scripts/lib/asked.ts";
import { PATH, unsaid } from "./lib/document.ts";
import { type Customer, chosen, type Order, programOf, type Reply, type Server, Shop, type Store } from "./lib/shop.ts";

const STEPS = 400;
const PROGRAM = join(import.meta.dir, "../src");

/** What a call gives, as the language and as JSON say it. */
type Gives = "nothing" | "money" | "goods" | "order" | "orders";

/** Something that somebody asks: over the web or in the shell, or time that goes by. An order is named by its number. */
interface Step {
  readonly web?: { readonly method: string; readonly path: string; readonly by: number | undefined; readonly body?: unknown };
  readonly command?: readonly string[];
  readonly minutes?: number;
  /** The same as a call of the program, and what it gives; none for a request that never becomes one. */
  readonly call?: string;
  readonly gives: Gives;
  /** The number that later steps know the order by that this one makes. */
  readonly order?: number;
  /** What a request that is no call is answered with. */
  readonly refused?: Reply;
}

const MONEY = ["100EUR", "30EUR", "5EUR"] as const;
const GOODS = [
  ["tea", "Tea", "3.50EUR"],
  ["cup", 'A cup, "blue"', "12EUR"],
  ["pen", "Füller", "0.99EUR"],
] as const;

const text = (t: string) => `"${t.replaceAll("\\", "\\\\").replaceAll('"', '\\"').replaceAll("\n", "\\n").replaceAll("{", "\\{")}"`;

/** The sequence. An order that was refused has a number too, and nobody can do anything with it. */
function steps(): readonly Step[] {
  let state = 7n;
  const draw = (n: number): number => {
    state = BigInt.asUintN(64, state * 6364136223846793005n + 1442695040888963407n);
    return Number(state >> 33n) % n;
  };
  const one = <T>(all: readonly T[]): T => all[draw(all.length)] as T;
  const out: Step[] = GOODS.map(([sku, name, price]) => supply(sku, name, price, 20));
  // Who placed each order.
  const orders: number[] = [];
  out.push(...NO_CALLS);
  while (out.length < STEPS) {
    const order = draw(Math.max(orders.length, 1));
    const of = `o${order}`;
    // Now and then somebody asks for what is not theirs.
    const by = draw(8) === 0 ? draw(MONEY.length) : (orders[order] ?? 0);
    switch (draw(orders.length === 0 ? 2 : 12)) {
      case 0:
        out.push(shelf(one([undefined, "5EUR", "12.00EUR", "0.5EUR"])));
        break;
      case 1:
      case 2:
      case 3: {
        const lines = Array.from({ length: 1 + draw(3) }, () => ({
          sku: one(["tea", "cup", "pen", "pen", "tea", "cup", "hat"]),
          count: 1 + draw(4),
        }));
        const note = one([undefined, null, 'to the "back" door', "ünï 🦀"]);
        const whose = draw(MONEY.length);
        out.push(place(whose, lines, note, orders.length));
        orders.push(whose);
        break;
      }
      case 4:
      case 5:
        out.push(web("POST", `/orders/{${of}}/pay`, by, `pay(u${by}, id: ${of})`, "order"));
        break;
      case 6:
        out.push(web("DELETE", `/orders/{${of}}`, by, `cancel(u${by}, id: ${of})`, "nothing"));
        break;
      case 7:
        out.push(web("GET", `/orders/{${of}}`, by, `order(u${by}, id: ${of})`, "order"));
        break;
      case 8: {
        const status = one([[], ["Open"], ["Paid", "Cancelled"], ["Expired"]]);
        const words = status.map((s, i) => `${i === 0 ? "?" : "&"}status=${s}`).join("");
        out.push(web("GET", `/orders${words}`, by, `mine(u${by}, status: Set(${status.join(", ")}))`, "orders"));
        break;
      }
      case 9:
        out.push(web("GET", "/card", by, `card(u${by})`, "money"));
        break;
      case 10: {
        const note = one([null, "later", "a\nb"]);
        const said = note === null ? "none" : `Some(${text(note)})`;
        out.push(web("PUT", `/orders/{${of}}/note`, by, `remark(u${by}, id: ${of}, note: ${said})`, "nothing", { note }));
        break;
      }
      default: {
        const [sku, name, price] = one(GOODS);
        out.push(one([wait(1 + draw(20)), supply(sku, name, price, 1 + draw(9))]));
      }
    }
  }
  return out;
}

function supply(sku: string, name: string, price: string, count: number): Step {
  const call = `supply(${text(sku)}, name: ${text(name)}, price: ${price}, count: ${count})`;
  return { command: ["supply", sku, name, price, String(count)], call, gives: "nothing" };
}

function web(method: string, path: string, by: number | undefined, call: string, gives: Gives, body?: unknown): Step {
  return { web: { method, path, by, body }, call, gives };
}

function shelf(under: string | undefined): Step {
  const [query, said] = under === undefined ? ["", ""] : [`?under=${under}`, `Some(${under})`];
  return web("GET", `/goods${query}`, undefined, `shelf(${said})`, "goods");
}

function place(by: number, lines: readonly { sku: string; count: number }[], note: string | null | undefined, n: number): Step {
  const said = lines.map((l) => `Line(${text(l.sku)}, count: ${l.count})`).join(", ");
  const more = note === undefined ? "" : `, note: ${note === null ? "none" : `Some(${text(note)})`}`;
  const body = note === undefined ? { lines } : { lines, note };
  return { ...web("POST", "/orders", by, `place(u${by}, lines: [${said}]${more})`, "order", body), order: n };
}

function wait(minutes: number): Step {
  return { minutes, call: `clock.advance(${minutes}min)`, gives: "nothing" };
}

function no(method: string, path: string, by: number | undefined, status: number, answer: object, body?: unknown): Step {
  return { web: { method, path, by, body }, gives: "nothing", refused: { status, body: JSON.stringify(answer) } };
}

const bad = (parameter: string, why: string) => ({ error: "BadRequest", parameter, why });

/** What is no call: the answers are those of libs/http/README.md. */
const NO_CALLS: readonly Step[] = [
  no("GET", "/orders", undefined, 401, { error: "Unauthorized" }),
  no("GET", "/order", 0, 404, { error: "NotFound" }),
  no("PATCH", "/orders", 0, 405, { error: "MethodNotAllowed" }),
  no("GET", "/goods?under=3USD", undefined, 400, bad("under", "expected Money[EUR]")),
  no("GET", "/goods?over=3EUR", undefined, 400, bad("over", "no parameter of this request")),
  no("GET", "/orders/one", 1, 400, bad("id", "expected Id[Order]")),
  no("GET", "/orders?status=Open&status=Gone", 1, 400, bad("status[1]", "expected Open | Paid | Cancelled | Expired")),
  no("GET", "/orders?status=Open&status=Open", 1, 400, bad("status", "an element twice")),
  no("POST", "/orders", 2, 400, bad("lines", "missing: List[Line] where 1 <= self.size <= 10")),
  no("POST", "/orders", 2, 400, bad("lines", "expected List[Line] where 1 <= self.size <= 10"), { lines: [] }),
  no("POST", "/orders", 2, 400, bad("lines[1].count", "expected 1..=99"), {
    lines: [
      { sku: "tea", count: 1 },
      { sku: "cup", count: 100 },
    ],
  }),
  no("POST", "/orders", 2, 400, bad("lines[0].count", "missing: 1..=99"), { lines: [{ sku: "tea" }] }),
  no("POST", "/orders", 2, 400, bad("lines[0].much", "no field of this record"), { lines: [{ sku: "tea", count: 1, much: 2 }] }),
  no("POST", "/orders", 2, 400, bad("lines[0].count", "an integer beyond 2^53"), { lines: [{ sku: "tea", count: 1e17 }] }),
  no("POST", "/orders", 2, 400, bad("note", "expected Text[1..=200]"), { lines: [{ sku: "tea", count: 1 }], note: "" }),
];

/** What is the same whoever answers: an id by the order in which it was first said, and a list of orders by those. */
class Names {
  private readonly names = new Map<string, string>();

  of(answer: string, gives: Gives): string {
    const named = answer.replace(/\b[0-9]{6,10}\b/g, (id) => {
      const name = this.names.get(id) ?? `#${String(this.names.size).padStart(4, "0")}`;
      this.names.set(id, name);
      return name;
    });
    const [, before = "", all = "", after = ""] = /^([^[]*\[)(.*)(\]\)?)$/.exec(named) ?? [];
    if (gives !== "orders" || all === "") return named;
    return (
      before +
      all
        .split(/, ?(?=\{"id":|Order\()/)
        .sort()
        .join(", ") +
      after
    );
  }
}

/** The sequence asked of servers that take turns, `each` steps a turn. */
async function answers(languages: readonly string[], each: number, all: readonly Step[]): Promise<readonly string[]> {
  using shop = new Shop(programOf(languages[0] ?? ""));
  const customers: Customer[] = MONEY.map((money) => shop.invite(money));
  const orders: number[] = [];
  const names = new Names();
  for (const { id } of customers) names.of(String(id), "nothing");
  const out: string[] = [];
  let server: Server | undefined;
  for (const [i, step] of all.entries()) {
    if (i % each === 0) {
      await server?.end();
      shop.use(programOf(languages[(i / each) % languages.length] ?? ""));
      server = await shop.serve();
    }
    if (server === undefined) throw new Error("no server");
    if (step.minutes !== undefined) shop.wait(step.minutes);
    if (step.command !== undefined) shop.run(...step.command);
    if (step.web === undefined) {
      out.push("");
      continue;
    }
    const { method, by, body } = step.web;
    const path = step.web.path.replace(/\{o([0-9]+)\}/, (_, n: string) => String(orders[Number(n)]));
    const reply = await server.ask(method, path, by === undefined ? undefined : customers[by]?.key, body);
    if (step.order !== undefined) orders.push(reply.status === 200 ? (JSON.parse(reply.body) as Order).id : step.order + 1);
    const why = unsaid(method, step.web.path, body, reply.status, reply.body);
    if (why !== undefined) throw new Error(`openapi.json: ${why}: ${method} ${path}: ${reply.status} ${reply.body}`);
    out.push(`${reply.status} ${names.of(reply.body, step.gives)}`);
  }
  await server?.end();
  return out;
}

/** What the engine says to the same calls, in the words of the language: `Ok(12.00EUR)`, `Err(fail Closed)`. */
function engine(all: readonly Step[], toolchain: string): readonly (string | undefined)[] {
  const statements = MONEY.map((money, i) => `let u${i} = invite(${money});`);
  const at: number[] = [];
  for (const [i, { call, order, minutes }] of all.entries()) {
    if (call === undefined) continue;
    at[i] = statements.length;
    statements.push(minutes === undefined ? `let r${i} = try_call(${call});` : `${call};`);
    if (order !== undefined) statements.push(`let o${order} = match r${i} { Ok(o) => o.id; Err(_) => Id(${order + 1}); }`);
  }
  const run = Bun.spawnSync([toolchain, "run", PROGRAM, statements.join("\n"), "--in", "shop", "--json"]);
  if (run.exitCode !== 0) throw new Error(`the engine: exit ${run.exitCode}: ${`${run.stdout}${run.stderr}`.slice(0, 2000)}`);
  const { did } = (JSON.parse(run.stdout.toString()) as { result: { did: readonly { answer?: string }[] } }).result;
  const names = new Names();
  for (const { answer = "" } of did.slice(0, MONEY.length)) names.of(answer, "nothing");
  return all.map((step, i) => {
    const said = did[at[i] ?? -1]?.answer;
    return step.web === undefined || said === undefined ? undefined : names.of(said, step.gives);
  });
}

const line = ({ sku, count }: Order["lines"][number]) => `Line(${text(sku)}, count: ${count})`;

/** `900000000000` as `15min`, the largest unit that says all of it. */
function time(ns: string): string {
  const units = [
    ["d", 86_400_000_000_000n],
    ["h", 3_600_000_000_000n],
    ["min", 60_000_000_000n],
  ] as const;
  const [unit, size] = units.find(([, size]) => BigInt(ns) % size === 0n) ?? ["ns", 1n];
  return `${BigInt(ns) / size}${unit}`;
}

/** The note has a label, so the engine says no more than that there is one: the servers are held against each other for it. */
const order = (o: Order) =>
  `Order(Id(${o.id}), owner: Id(${o.owner}), lines: [${o.lines.map(line).join(", ")}], total: ${o.total}, until: ${time(o.until)}, status: ${o.status}${o.note === null ? "" : ", note: ?pii"})`;

const READ: Readonly<Record<Gives, (body: string) => string>> = {
  nothing: (body) => (body === "" ? "()" : `not nothing: ${body}`),
  money: (body) => JSON.parse(body) as string,
  goods: (body) => {
    const all = JSON.parse(body) as Store["goods"];
    return `[${all.map((g) => `Good(${text(g.sku)}, name: ${text(g.name)}, price: ${g.price}, stock: ${g.stock})`).join(", ")}]`;
  },
  order: (body) => order(JSON.parse(body) as Order),
  orders: (body) => `[${(JSON.parse(body) as Order[]).map(order).join(", ")}]`,
};

/** The refusals of the shop: the status by libs/http/README.md, and the data. */
const REFUSED: Readonly<Record<string, readonly [number, (data: never) => string]>> = {
  NotFound: [404, () => ""],
  NoSuchGood: [409, () => ""],
  Twice: [409, () => ""],
  Closed: [409, () => ""],
  Short: [409, ({ sku, left }: { sku: string; left: number }) => `(${text(sku)}, ${left})`],
  Declined: [402, ({ missing }: { missing: string }) => `(${missing})`],
};

/** An answer of a server in the words of the engine. */
function said(answer: string, gives: Gives): string {
  const status = Number(answer.slice(0, 3));
  // Behind a name an id has no form that JSON knows.
  const body = answer.slice(4).replace(/#([0-9]{4})/g, "1$1");
  const id = (t: string) => t.replace(/Id\(1([0-9]{4})\)/g, "Id(#$1)");
  if (status === 200 || status === 204) return `Ok(${id(READ[gives](body))})`;
  const { error, data } = JSON.parse(body) as { error: string; data?: unknown };
  const [of, shown] = REFUSED[error] ?? [0, () => ""];
  return status === of ? `Err(fail ${error}${shown(data as never)})` : `${error} with ${status}`;
}

const languages = chosen();
const document = readFileSync(PATH, "utf8");
for (const language of languages) {
  const { stdout } = Bun.spawnSync([programOf(language), "openapi"]);
  if (stdout.toString() !== document) throw new Error(`${language}: \`openapi\` prints another document than openapi.json has`);
}
const built = Bun.spawnSync([join(import.meta.dir, "../../../bin/toolchain")]);
if (!built.success) throw new Error(built.stderr.toString());
const toolchain = built.stdout.toString().trim();
const all = steps();
const runs = new Map<string, readonly string[]>();
for (const language of languages) runs.set(language, await answers([language], STEPS, all));
if (languages.length > 1) runs.set(`${languages.join(" and ")} in turns`, await answers(languages, 20, all));

let wrongs = 0;
function wrong(i: number, want: string, who: string, got: string | undefined): void {
  wrongs += 1;
  if (wrongs <= 10) console.error(`${i}: ${JSON.stringify(all[i]?.web)}\n  not ${want}\n  ${who}: ${got}`);
}
const [[first = "", answered = []] = []] = runs;
const meant = engine(all, toolchain);
for (const [i, { web, gives, refused }] of all.entries()) {
  const got = answered[i] ?? "";
  for (const [who, theirs] of runs) if (theirs[i] !== got) wrong(i, got, who, theirs[i]);
  if (web === undefined) continue;
  const want = refused === undefined ? (meant[i] ?? "a call") : `${refused.status} ${refused.body}`;
  const it = refused === undefined ? said(got, gives) : got;
  if (it !== want) wrong(i, want, first, it);
}
const kinds = new Map<string, number>();
for (const kind of answered.filter((a) => a !== "").map((a) => a.slice(0, 3))) kinds.set(kind, (kinds.get(kind) ?? 0) + 1);
const counted = [...kinds].sort().map(([kind, n]) => `${n} are ${kind}`);
console.log(
  `${all.length} steps of the engine, ${[...runs.keys()].join(", ")}: ${wrongs === 0 ? "every answer is the same" : `${wrongs} differ`}`,
);
console.log(counted.join(", "));
asked(all.length * runs.size, "steps");
process.exit(wrongs === 0 ? 0 : 1);
