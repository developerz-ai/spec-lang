// Fifty customers at once, who want more than there is; after them every law of the shop holds of what is stored. Then the
// same with the server killed in between: what was answered is there. Then requests that come when more is due than one
// turn does: each has its answer. Then a store that takes no write for a while.
// Usage: bun scripts/crowd.ts [backend]...

import { asked } from "../../../scripts/lib/asked.ts";
import { type Customer, cents, chosen, type Order, programOf, type Reply, type Server, Shop, type Store } from "./lib/shop.ts";

const CUSTOMERS = 50;
const ROUNDS = 12;
const KILLS = 8;
const MONEY = "60.00EUR";
const STOCK: Readonly<Record<string, number>> = { tea: 120, cup: 40, pen: 7 };
const PRICES: Readonly<Record<string, string>> = { tea: "3.50EUR", cup: "12.00EUR", pen: "0.99EUR" };

/** The same numbers at each run. */
function numbers(seed: number): (n: number) => number {
  let state = BigInt(seed);
  return (n) => {
    state = BigInt.asUintN(64, state * 6364136223846793005n + 1442695040888963407n);
    return Number(state >> 33n) % n;
  };
}

/** The shop did what it may not; any other error is of a connection that ended. */
class Broken extends Error {}

function check(holds: boolean, what: string): void {
  if (!holds) throw new Broken(what);
}

const sum = (all: readonly number[]) => all.reduce((a, b) => a + b, 0);

/** The laws of src/shop.slg, asked of the file itself. */
function lawful({ Order, goods, cards, payments }: Store): void {
  for (const { sku, stock } of goods) {
    const kept = Order.filter((o) => o.status === "Open" || o.status === "Paid").flatMap((o) => o.lines);
    const held = sum(kept.filter((l) => l.sku === sku).map((l) => l.count));
    check(stock >= 0 && stock + held === STOCK[sku], `${sku}: ${stock} on the shelf and ${held} in orders are not ${STOCK[sku]}`);
  }
  for (const { id, status, total } of Order) {
    const paid = payments.filter((p) => p.order === id);
    check(paid.length === (status === "Paid" ? 1 : 0), `an order that is ${status} has ${paid.length} payments`);
    check(
      paid.every((p) => p.amount === total),
      "a payment is not the sum of its order",
    );
  }
  const money = sum(cards.map(([, left]) => cents(left))) + sum(payments.map((p) => cents(p.amount)));
  check(money === cards.length * cents(MONEY), `there are ${money} cents`);
}

/** What a customer knows of an order: what the last answer said, or nothing while one is awaited. */
type Known = Order["status"] | undefined;

interface Seen {
  readonly orders: Map<number, Known>;
  asked: number;
  refused: number;
}

/** One customer: places, pays, gives up, looks; each answer is held against what it may be. */
async function shops(server: Server, me: Customer, mine: Set<number>, draw: (n: number) => number, seen: Seen): Promise<void> {
  const ask = async (method: string, path: string, body?: unknown): Promise<Reply> => {
    const reply = await server.ask(method, path, me.key, body);
    seen.asked += 1;
    if (reply.status === 402 || reply.status === 409) seen.refused += 1;
    check([200, 204, 402, 409].includes(reply.status), `${method} ${path}: ${reply.status} ${reply.body}`);
    return reply;
  };
  const skus = Object.keys(STOCK);
  for (let round = 0; round < ROUNDS; round++) {
    const id = [...mine][draw(Math.max(1, mine.size))];
    const what = id === undefined ? draw(3) : draw(6);
    if (what <= 1) {
      const sku = skus[draw(skus.length)];
      const { status, body } = await ask("POST", "/orders", { lines: [{ sku, count: 1 + draw(3) }] });
      if (status !== 200) continue;
      const order = JSON.parse(body) as Order;
      check(order.owner === me.id && order.status === "Open", `an order that is not mine: ${body}`);
      mine.add(order.id);
      seen.orders.set(order.id, "Open");
    } else if ((what === 3 || what === 4) && id !== undefined) {
      const before = seen.orders.get(id);
      seen.orders.set(id, undefined);
      const { status } = await ask(what === 3 ? "POST" : "DELETE", `/orders/${id}${what === 3 ? "/pay" : ""}`);
      seen.orders.set(id, status >= 400 ? before : what === 3 ? "Paid" : "Cancelled");
    } else {
      const all = JSON.parse((await ask("GET", "/orders")).body) as Order[];
      check(
        all.every((o) => o.owner === me.id),
        "an order of somebody else",
      );
      const told = new Map(all.map((o) => [o.id, o.status]));
      for (const id of mine) {
        const [was, is] = [seen.orders.get(id), told.get(id)];
        check(is !== undefined && (was === undefined || was === is), `an order that was ${was} is ${is ?? "gone"}`);
      }
      for (const [id, status] of told) {
        mine.add(id);
        seen.orders.set(id, status);
      }
    }
  }
}

/** Everything that was answered is in the store. */
function answeredIsStored(store: Store, { orders }: Seen): void {
  const stored = new Map(store.Order.map((o) => [o.id, o.status]));
  for (const [id, was] of orders) {
    const is = stored.get(id);
    check(is !== undefined && (was === undefined || was === is), `an order that was ${was} is ${is ?? "gone"}`);
  }
}

function open(language: string, size = CUSTOMERS): { shop: Shop; customers: readonly Customer[] } {
  const shop = new Shop(programOf(language));
  const customers = Array.from({ length: size }, () => shop.invite(MONEY));
  for (const [sku, stock] of Object.entries(STOCK)) shop.run("supply", sku, sku, PRICES[sku] ?? "", String(stock));
  return { shop, customers };
}

let requests = 0;

async function crowd(language: string): Promise<void> {
  const { shop, customers } = open(language);
  using _ = shop;
  const server = await shop.serve();
  const seen: Seen = { orders: new Map(), asked: 0, refused: 0 };
  const began = performance.now();
  await Promise.all(customers.map((c, i) => shops(server, c, new Set(), numbers(i), seen)));
  const ms = performance.now() - began;
  await server.end();
  lawful(shop.store());
  answeredIsStored(shop.store(), seen);
  check(shop.store().Order.length === seen.orders.size, "an order that nobody was told of");
  requests += seen.asked;
  check(seen.refused > 0, "nobody was refused: the crowd was too small to ask anything");
  console.log(
    `${language}: ${seen.asked} requests of ${CUSTOMERS} at once, ${seen.refused} refused, in ${Math.round(ms)} ms; every law holds`,
  );
}

async function kills(language: string): Promise<void> {
  const { shop, customers } = open(language);
  using _ = shop;
  const seen: Seen = { orders: new Map(), asked: 0, refused: 0 };
  const orders = customers.map(() => new Set<number>());
  const draw = numbers(99);
  for (let i = 0; i < KILLS; i++) {
    const server = await shop.serve();
    // After so many answers, however fast the machine is.
    const enough = seen.asked + 20 + draw(200);
    let isOver = false;
    const all = Promise.allSettled(customers.map((c, n) => shops(server, c, orders[n] ?? new Set(), numbers(1000 * i + n), seen))).finally(
      () => {
        isOver = true;
      },
    );
    while (seen.asked < enough && !isOver) await Bun.sleep(1);
    check(!isOver, "nobody was asking any more when it was killed");
    await server.kill();
    // Whoever asks when it is killed hears nothing.
    for (const one of await all) if (one.status === "rejected" && one.reason instanceof Broken) throw one.reason;
    lawful(shop.store());
    answeredIsStored(shop.store(), seen);
  }
  const server = await shop.serve();
  check((await server.ask("GET", "/goods")).status === 200, "after the kills it does not answer");
  await server.end();
  const stored = shop.store().Order.length;
  console.log(`${language}: killed ${KILLS} times after ${seen.asked} answers; all of ${stored} orders are what was answered`);
}

/** What is due goes first, as much as a turn has room for; who asks meanwhile must not be forgotten behind it. */
async function late(language: string): Promise<void> {
  const { shop, customers } = open(language, 5);
  using _ = shop;
  const server = await shop.serve();
  let placed = 0;
  // Something falls due each minute, and a turn does 10,000 things: one less, as many, one more, and twice as many.
  for (const minutes of [9_999, 10_000, 10_001, 20_000]) {
    shop.wait(minutes);
    const all = await Promise.all(
      customers.flatMap((c) => [
        server.ask("POST", "/orders", c.key, { lines: [{ sku: "tea", count: 1 }] }),
        server.ask("GET", "/orders", c.key),
      ]),
    );
    placed += customers.length;
    const told = all.map((r) => r.status);
    check(
      told.every((status) => status === 200),
      `${minutes} minutes late: ${told.join(", ")}`,
    );
  }
  check(server.log.includes("catching up: due since"), "no turn was full: nothing was asked");
  await server.end();
  lawful(shop.store());
  check(shop.store().Order.length === placed, `${shop.store().Order.length} orders are stored of ${placed}`);
  console.log(`${language}: ${2 * placed} requests that came behind up to 20,000 things that were due have their answers`);
}

/** Until it is so, for ten seconds: a server tries a store again each second. */
async function soon(is: () => boolean | Promise<boolean>, what: string): Promise<void> {
  const end = performance.now() + 10_000;
  while (!(await is())) {
    check(performance.now() < end, what);
    await Bun.sleep(100);
  }
}

/** A folder that takes no file, as a full disk: whoever asks is told so, nobody ends, and afterwards all goes on. */
async function full(language: string): Promise<void> {
  const { shop, customers } = open(language, 1);
  using _ = shop;
  const key = customers[0]?.key;
  const places = async (server: Server) => (await server.ask("POST", "/orders", key, { lines: [{ sku: "tea", count: 1 }] })).status;
  const server = await shop.serve();
  check((await places(server)) === 200, "nothing is wrong yet");
  shop.takesFiles(false);
  check((await places(server)) === 503, "it says that it wrote what nobody could write");
  // Something falls due, and nobody asks.
  shop.wait(1);
  await Bun.sleep(3_000);
  check(server.lives, `it ended: ${server.log.slice(-200)}`);
  check((await places(server)) === 503, "it answers no more");
  shop.takesFiles(true);
  await soon(async () => (await places(server)) === 200, "it does not go on");
  await server.end();
  lawful(shop.store());
  check(shop.store().Order.length === 2, `${shop.store().Order.length} orders are stored of 2`);

  // Lines are sent, and then taken out of the store: they are sent once, however long it does not let go of them.
  shop.leave(["a", "b"]);
  shop.takesFiles(false);
  const next = await shop.serve();
  await Bun.sleep(3_000);
  check(next.lives, `it ended with lines to send: ${next.log.slice(-200)}`);
  check((await next.ask("GET", "/goods")).status === 200, "it answers no question");
  shop.takesFiles(true);
  await soon(() => shop.store().kernel.lines.length === 0, "the lines are there still");
  await next.end();
  check((await next.out) === "a\nb\n", `it said ${JSON.stringify(await next.out)}`);
  console.log(`${language}: a store that takes no write for a while costs nobody the server, and no line comes twice`);
}

const isRoot = process.getuid?.() === 0;
if (isRoot) console.log("not asked, for root writes everywhere: a store that takes no write for a while");
for (const language of chosen()) {
  await crowd(language);
  await kills(language);
  await late(language);
  if (!isRoot) await full(language);
}
asked(requests, "requests of the crowd");
