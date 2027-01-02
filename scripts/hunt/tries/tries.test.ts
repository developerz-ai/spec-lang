import { describe, expect, it } from "bun:test";
import { Rng } from "../rng.ts";
import { draw, less, type Shop, type Stmt, textOf, triesOf } from "./shop.ts";
import { type Ask, alone, plansOf, tried, unclaimed } from "./world.ts";

const WORLD = ["begin(7, n: 2)", 'pay(7, at: url"https://shop.example/")'];
const ONE = [WORLD];

/** What the engine says of the rows of one test: each `found` as it prints a text. */
const saying = (...rows: string[]): string =>
  JSON.stringify({
    diagnostics: rows.map((found) => ({ code: "F-CASE", severity: "failure", message: "", found: JSON.stringify(found) })),
    result: { checks: rows.map((_, i) => ({ check: `shop.probe_0 case[${i}]`, diagnostic: i })) },
  });
type Flags = { isAnother?: boolean; isByHand?: boolean; isOver?: boolean; failsOtherwise?: boolean; calls?: number };
const row = (states: string, calls: string[], f: Flags = {}): string =>
  `${!!f.isAnother} ${!!f.isByHand} ${!!f.isOver} ${!!f.failsOtherwise} ${f.calls ?? 2}\n${states}\n${JSON.stringify(calls)}`;
const answering =
  (...rows: string[]): Ask =>
  async () =>
    saying(...rows);

const call = (site: string): Stmt => ({ head: `http.call(at, body: "${site} {order}", inside: true);` });
const shop = (...body: Stmt[]): Shop => ({
  decls: new Map([
    ["count", "state count: Map[No, Int];"],
    ["paid", "state paid: Set[No];"],
  ]),
  places: ["count"],
  given: "",
  tasks: [{ name: "settle", notes: ["@retry(3, backoff: 10ms, on: Unreachable)"], params: "", body }],
});

describe("a shop whose task is tried again", () => {
  it("is the same for the same seed and number", () => {
    expect(textOf(draw(new Rng(3, 7)))).toBe(textOf(draw(new Rng(3, 7))));
    expect(textOf(draw(new Rng(3, 7)))).not.toBe(textOf(draw(new Rng(3, 8))));
  });

  it("asks somebody in `settle`, is tried again or started again, and has only what it names", () => {
    for (let i = 0; i < 60; i++) {
      const text = textOf(draw(new Rng(1, i)));
      const settle = text.slice(text.indexOf("task settle"));
      expect(settle).toMatch(/http\.call\((at|OTHER), /);
      expect(text).toMatch(/@(retry|idempotent)\([^\n]*\)\n(@[^\n]*\n)*task settle/);
      for (const [, name] of text.matchAll(/^(?:state|rule|fn|event) (\w+)/gm)) {
        if (name === "paid" || name?.startsWith("on_")) continue;
        expect(text.match(new RegExp(`\\b${name}\\b`, "g"))?.length, `${name} in\n${text}`).toBeGreaterThan(1);
      }
    }
  });

  it("holds each form that the check has a rule for, and that two runs can be compared over", () => {
    const forms = {
      "a record of another entry": /\((orders|bills)\[8\] else /,
      "a record under its own number": /bills\[to\.id\] = to;/,
      "found by its number": /\.find\(b => b\.id == order\)/,
      "asked again at once": /else http\.call|Err\(_\) => http\.call/,
      "a key out of a name": /-> key\d+\)/,
      "a key by a function": /headers: keyed\(/,
      "a map that is changed": /heads\d+\["Idempotency-Key"\] = /,
      "a map that something is taken out of": /heads\d+\.remove\(/,
      "a map that a condition picks": /then Map\("Idempotency-Key"/,
      "the key of the run": /\{run\.key\}/,
      "a reply that is kept": /@idempotent\(order\)\nrule kept_/,
      "a guard of the task": /@guard\([^\n]*\n(@[^\n]*\n)*task settle/,
      "a guard of a task that it calls": /@guard\([^\n]*\n(@[^\n]*\n)*task part/,
      "a guard of a step": /@guard\([^\n]*\n(@[^\n]*\n)*rule guarded_/,
      "two at a time": /\ball\(/,
      "whoever is first": /\brace\(/,
      "a task in a `try_call`": /try_call\(part/,
      "each entry, in the task": /for one\d+ in \w+\.entries/,
      "each entry, in a step": /rule sweep_/,
      "a stage": /match [^\n]* \{\n\s*(New|Taken) =>/,
      "yes and no": /\n\s*true =>/,
      "whoever is only looked at": /http\.Get/,
      "a second address": /http\.call\(OTHER/,
      "a run beside it": /part\d\.start\(/,
      "somebody who listens": /@on\(grown_/,
    };
    const texts = Array.from({ length: 1500 }, (_, i) => textOf(draw(new Rng(2, i))));
    for (const [form, is] of Object.entries(forms)) expect(texts.filter((x) => is.test(x)).length, form).toBeGreaterThanOrEqual(10);
  });

  it("names nothing outside of the block that it is bound in", () => {
    const nameOf = (head: string) => /^(?:let|var|for) (\w+)/.exec(head)?.[1] ?? /^Some\((\w+)\) =>$/.exec(head)?.[1];
    /** What is named in a body and not bound there by then, of all that the shop binds. */
    const unbound = (body: Stmt[], known: Set<string>, all: Set<string>): string[] => {
      const own = new Set(known);
      return body.flatMap((s) => {
        const bound = nameOf(s.head);
        const words = (s.head.replace(/^(let|var|for) \w+/, "").match(/\w+/g) ?? []).filter(
          (w) => w !== bound && all.has(w) && !own.has(w),
        );
        const inside = s.body === undefined || bound === undefined ? own : new Set([...own, bound]);
        const deeper = [s.body ?? [], s.other ?? []].flatMap((of) => unbound(of, inside, all));
        if (s.body === undefined && bound !== undefined) own.add(bound);
        return [...words, ...deeper];
      });
    };
    const bindsIn = (body: Stmt[]): string[] =>
      body.flatMap((s) => [nameOf(s.head) ?? [], bindsIn(s.body ?? []), bindsIn(s.other ?? [])].flat());
    const isTried = (body: Stmt[]): boolean => body.some((s) => s.head === "Ok(_) =>" || isTried(s.body ?? []));
    let arms = 0;
    for (let i = 0; i < 1500; i++)
      for (const task of draw(new Rng(2, i)).tasks) {
        if (isTried(task.body)) arms++;
        expect([i, unbound(task.body, new Set(), new Set(bindsIn(task.body)))]).toEqual([i, []]);
      }
    expect(arms).toBeGreaterThan(10);
  });

  it("is cut down by a statement, by the block around some, and by a note", () => {
    const whole = shop({ head: "if order in paid", body: [call("a"), call("b")] }, call("c"));
    const bodies = [...less(whole)].map((s) =>
      s.tasks[0]?.body.map((x) => (x.body === undefined ? x.head : [x.head, ...x.body.map((y) => y.head)])),
    );
    const [a, b, c] = ["a", "b", "c"].map((x) => call(x).head);
    const asks = "if order in paid";
    // The one note of `settle` stays: without it nobody tries it again.
    expect(bodies).toEqual([[c], [a, b, c], [[asks, b], c], [[asks, a], c], [[asks, a, b]]] as typeof bodies);
  });

  it("says how often it is tried", () => {
    expect(triesOf(shop())).toBe(3);
    expect(triesOf({ ...shop(), tasks: [] })).toBe(1);
  });
});

describe("a run that lost answers", () => {
  it("loses each of the first seven alone and with another, and as many in a row as there are tries", () => {
    const plans = plansOf(2);
    expect(plans).toContain("x");
    expect(plans).toContain(". . x");
    expect(plans).toContain("x . x");
    expect(plans).toContain(". . . x x");
    expect(plans).toContain("x x x x");
    expect(new Set(plans).size).toBe(plans.length);
    const alone = plans.filter((plan) => plan.split("x").length === 2);
    expect(alone.map((plan) => plan.length)).toEqual([1, 3, 5, 7, 9, 11, 13]);
  });

  it("is held against the one that lost none", async () => {
    const whole = row("count = Map(7 -> 3)", ["a 7 Map()"], { calls: 1 });
    const of = async (failed: string) => {
      const said = await tried(answering(whole, failed), shop(), ["x"], ONE);
      if ("broken" in said) throw new Error(said.broken);
      return [said.asked, said.red?.kind, said.red?.isByHand];
    };
    expect(await of(row("count = Map(7 -> 3)", ["a 7 Map()"]))).toEqual([1, undefined, undefined]);
    expect(await of(row("count = Map(7 -> 4)", ["a 7 Map()"]))).toEqual([1, "state", false]);
    expect(await of(row("count = Map(7 -> 3)", []))).toEqual([1, "call", false]);
    expect(await of(row("count = Map(7 -> 3)", ["a 7 Map()", "b 7 Map()"], { isByHand: true }))).toEqual([1, "call", true]);
    // Over for good: a finding only when it is not for the answers that it lost.
    expect(await of(row("count = Map()", [], { isOver: true }))).toEqual([0, undefined, undefined]);
    expect(await of(row("count = Map()", [], { isOver: true, failsOtherwise: true }))).toEqual([0, "never ends", false]);
    // Begun anew it is another run, and a plan that names a call which was never made lost nothing.
    expect(await of(row("count = Map(7 -> 4)", [], { isAnother: true }))).toEqual([0, undefined, undefined]);
    expect(await of(row("count = Map(7 -> 4)", [], { calls: 0 }))).toEqual([0, undefined, undefined]);
  });

  it("may say another thing behind ` ~ `, which is a text and no other call", async () => {
    const [whole, failed] = ["2", "3"].map((n) => row("count = Map()", [`a 7 ~ ${n} Map()`]));
    const said = await tried(answering(whole as string, failed as string), shop(), ["x"], ONE);
    expect("red" in said && said.red?.kind).toBe("text");
  });

  it("is broken when the program is none", async () => {
    const ask: Ask = async () => JSON.stringify({ diagnostics: [{ code: "E-PARSE", severity: "error", message: "no" }], result: {} });
    expect(await tried(ask, shop(), ["x"], ONE)).toEqual({ broken: "E-PARSE no" });
  });
});

describe("a find that the check does not claim to see", () => {
  const red = { world: 0, plan: "x", kind: "call" as const, isByHand: false, whole: `count = Map()\n["b 7 Map()"]`, failed: "" };
  const same = row("count = Map()", ["b 7 Map()"]);

  it("goes a way that the first try did not take: without it nothing is red", async () => {
    const asks: string[] = [];
    const ask: Ask = async (text) => {
      asks.push(text);
      return saying(same, same);
    };
    expect(await unclaimed(ask, shop({ head: "if order in paid", body: [call("a")] }, call("b")), red)).toBe("way");
    expect(asks[0]).not.toContain('"a {order}"');
  });

  it("is one that it claims where the first try went that way, or nothing branches", async () => {
    const other = row("count = Map()", []);
    expect(await unclaimed(answering(other, other), shop({ head: "if order in paid", body: [call("a")] }, call("b")), red)).toBeUndefined();
    expect(await unclaimed(answering(same, same), shop(call("a"), call("b")), red)).toBeUndefined();
  });

  it("fails in what it calls for what a step took away, also with a guard of its own that lets it through", async () => {
    const never = { ...red, kind: "never ends" as const };
    const dead = row("count = Map()", [], { isOver: true, failsOtherwise: true });
    const guard = { head: "let x = count[order] else fail Gone;" };
    const calls = { head: "let y = need_count(order);" };
    const engine: Ask = async (text) => saying(same, /count\[order\] else fail/.test(text) ? dead : same);
    const need = "@fails(Gone)\nfn need_count(order: No) -> Int = count[order] else fail Gone;";
    const needing = (...body: Stmt[]): Shop => {
      const of = shop(...body);
      return { ...of, decls: new Map([...of.decls, ["need_count", need]]) };
    };
    expect(await unclaimed(engine, needing(calls, call("b")), never)).toBe("called");
    expect(await unclaimed(engine, needing(guard, calls, call("b")), never)).toBe("called");
    expect(await unclaimed(engine, needing(guard, call("b")), never)).toBeUndefined();
    // Nothing in it has a guard, and still it fails: whatever that is, nobody has named it.
    expect(await unclaimed(answering(same, dead), needing(call("b")), never)).toBeUndefined();
    expect(await unclaimed(answering(same, dead), needing(calls, call("b")), never)).toBeUndefined();
    const field = ["set_got_of", "rule set_got_of(order: No, to: Int) = { orders[order].got = to; }"] as const;
    const sets = { ...shop({ head: "set_got_of(order, to: 1);" }), decls: new Map([field]) };
    const bare: Ask = async (text) => saying(same, text.includes("= { orders[order].got") ? dead : same);
    expect(await unclaimed(bare, sets, never)).toBe("called");
    // What the task itself is guarded by the check does claim to see.
    const [plain, asks] = [shop(call("b")), "@guard(order in count else Gone)"];
    const guarded = { ...plain, tasks: plain.tasks.map((t) => ({ ...t, notes: [asks, ...t.notes] })) };
    const byNote: Ask = async (text) => saying(same, text.includes(asks) ? dead : same);
    expect(await unclaimed(byNote, guarded, never)).toBeUndefined();
    const part = { name: "part1", notes: [asks], params: "", body: [call("a")] };
    const calling = shop({ head: "part1(order, at: at);" }, call("b"));
    expect(await unclaimed(byNote, { ...calling, tasks: [part, ...calling.tasks] }, never)).toBe("called");
  });

  it("saves a number made of the whole state with the record: with another number nothing is red", async () => {
    const saves = (of: string) => ({ ...shop({ head: `set_count(order, to: x.with(got: ${of}));` }, call("b")) });
    const ask: Ask = async (text) => (text.includes("count.size") ? saying(same, row("count = Map()", [])) : saying(same, same));
    expect(await unclaimed(ask, saves("count.size"), red)).toBe("whole");
    expect(await unclaimed(ask, saves("x.got"), red)).toBeUndefined();
  });

  it("is none of these where the shop without it no longer makes the call that lost its answer", async () => {
    const none = row("count = Map()", [], { calls: 0 });
    const saves = shop({ head: "set_count(order, to: x.with(got: count.size));" }, call("b"));
    const whole: Ask = async (text) => saying(same, text.includes("count.size") ? row("count = Map()", []) : none);
    expect(await unclaimed(whole, saves, red)).toBeUndefined();
    expect(await unclaimed(answering(same, none), shop({ head: "if order in paid", body: [call("a")] }, call("b")), red)).toBeUndefined();
    const never = { ...red, kind: "never ends" as const };
    const calls = shop({ head: "let y = need_count(order);" }, call("b"));
    const needing = {
      ...calls,
      decls: new Map([...calls.decls, ["need_count", "@fails(Gone)\nfn need_count(order: No) -> Int = count[order] else fail Gone;"]]),
    };
    const dead = row("count = Map()", [], { isOver: true, failsOtherwise: true });
    const engine: Ask = async (text) => saying(same, text.includes("count[order] else fail") ? dead : none);
    expect(await unclaimed(engine, needing, never)).toBeUndefined();
  });

  it("only looks, and is started again by hand: with `@retry`, or with a call that has a body, it is one that it claims", async () => {
    const byHand = { ...red, kind: "state" as const, isByHand: true };
    const get = { head: "http.call(at, method: http.Get, inside: true);" };
    const other = answering(row("count = Map()", []), row("count = Map()", []));
    const once = (s: Shop): Shop => ({ ...s, tasks: s.tasks.map((t) => ({ ...t, notes: ["@idempotent(order)"] })) });
    expect(await unclaimed(other, once(shop(get)), byHand)).toBe("looks");
    expect(await unclaimed(other, shop(get), byHand)).toBeUndefined();
    expect(await unclaimed(other, once(shop(get, call("b"))), byHand)).toBeUndefined();
  });

  it("has the number of a run in a key, which a lost answer moves", async () => {
    const keyed = (nr: number) => row("count = Map()", [`b 8 Map("Idempotency-Key" -> "#${nr}-b-8")`]);
    const said = await tried(answering(keyed(2), keyed(3)), shop(), ["x"], ONE);
    expect("red" in said ? said.red : undefined).toBeUndefined();
  });

  it("has a run beside it", async () => {
    const beside = shop({ head: "part1.start(order, given: 1, at: at);" }, call("b"));
    expect(await unclaimed(answering(same, same), beside, red)).toBe("beside");
    expect(alone(beside).tasks[0]?.body[0]?.head).toBe("part1(order, given: 1, at: at);");
  });
});
