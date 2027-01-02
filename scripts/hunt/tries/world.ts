// A run of a task that lost some answers and ended well leaves the world of the run that lost none: the same states, and the
// same calls that were answered. Asked in the engine, by tests put behind the program, with an `http` that loses the answers
// that a plan names.
import { noneOf, type Shop, type Stmt, textOf, triesOf } from "./shop.ts";

/** What is asked of a shop: its commands in one order, `pay` last. */
const PAY = (order: number) => `pay(${order}, at: url"https://shop.example/")`;
export const WORLDS: string[][] = [["begin(7, n: 2)", PAY(7)], [PAY(7)], ["begin(7, n: 0)", "begin(8, n: 1)", PAY(7), PAY(8)]];

/** Of the calls in order, which lose their answer: `. x` the second. */
export type Plan = string;
const LOST = "x";

/**
 * `state` or `call`: another state, or a call that is missing or one too many. `never ends`: a later try fails for something
 * else than a lost answer. `text`: only what a body says besides.
 */
export type Kind = "state" | "call" | "never ends" | "text";
const KINDS: Kind[] = ["state", "call", "never ends", "text"];
/** `isByHand`: the tries were over, and somebody has started it again. */
export type Red = { world: number; plan: Plan; kind: Kind; isByHand: boolean; whole: string; failed: string };
/** `asked`: how many runs lost answers and ended well. `wholes`: the world of the run that lost none, for each of WORLDS. */
export type Said = { asked: number; red?: Red; wholes: string[] } | { broken: string };

/** Asks the engine for a program and gives its JSON. */
export type Ask = (text: string) => Promise<string>;
export type Diag = { code: string; severity: string; message: string; found?: string };
type Reply = { diagnostics: Diag[]; result: { checks?: { check: string; diagnostic?: number }[] } };

const PRETEND = `
handler Losing(plans: mut List[Text] = [], came: mut List[http.Call] = []) = {
  http.send(request) -> came.push(request.call);
  http.refuse(_, _) -> fail Unreachable;
  http.answer(request) -> probe_answer(probe_is_lost(plans, i: probe_last(came, asked: request.call)));
  http.calls -> came;
  http.reply(_, body) -> plans.push(body);
}

fn probe_is_lost(plans: List[Text], i: Int) -> Bool = (plans.flat_map(p => p.split(" ")).get(i) else ".") == "${LOST}";

// Two that are asked beside each other are both sent before the first is answered.
fn probe_last(came: List[http.Call], asked: http.Call) -> Int = (0..<came.size).filter(i => came[i] == asked).max() else 0;

@fails(Unreachable)
fn probe_answer(is_lost: Bool) -> http.Reply = {
  if is_lost { fail Unreachable; }
  return http.Reply(200, body: "done");
}

// Who only looks may look as often as they like.
fn probe_answered(came: List[http.Call], plan: Text) -> List[Text] = (0..<came.size)
  .filter(i => came[i].method != http.Get and not probe_is_lost([plan], i: i))
  .map(i => "{came[i].body} {came[i].headers} {came[i].url}")
  .distinct()
  .sort();
`;

/**
 * Each of the first seven answers lost alone, and each two of them; as many in a row as there are tries, from each of the first
 * four on; and from the first on twice as many. An answer behind the seventh is lost only as one of such a row.
 */
export function plansOf(tries: number): Plan[] {
  const at = (...ks: number[]): Plan => Array.from({ length: Math.max(...ks) + 1 }, (_, i) => (ks.includes(i) ? LOST : ".")).join(" ");
  const upTo = (n: number) => Array.from({ length: n }, (_, i) => i);
  const plans = upTo(7).flatMap((k) => [at(k), ...upTo(k).map((i) => at(i, k))]);
  const inRow = upTo(4).map((k) => at(...upTo(tries).map((i) => i + k)));
  return [...new Set([...plans, ...inRow, at(...upTo(2 * tries))])];
}

const statesOf = (text: string): string[] => [...text.matchAll(/^state (\w+):/gm)].map((m) => m[1] as string);

/**
 * The program with one test for each world, and in it a row for each plan, the first of which loses nothing. A run that is
 * over is started again by hand, three times at most. A run that begins anew under another key, or without one, is another
 * run, and nobody says that it is the same.
 */
function probed(shop: Shop, worlds: string[][], plans: Plan[]): string {
  // The waits between the tries move the clock; the check of whether a step may be repeated has said what it says already.
  const asked = textOf(shop)
    .replace(/, backoff: 10ms/g, "")
    .replace(/((?:^@[^\n]*\n)*)^task /gm, '@assume("this is what is asked")\n$&');
  const spent = "tasks.dead.sum(dead => dead.attempt)";
  const others = 'tasks.dead.filter(dead => dead.error != "Unreachable").size';
  const tests = worlds.map((commands, w) => {
    const runs = commands.flatMap((command, i) => {
      const run = (name: string) => [`let ${name}${i} = try_call(${command});`, "tasks.drain();"];
      if (command.startsWith("begin")) return run("reply");
      return [
        `probe_was = ${spent};`,
        `probe_others = ${others};`,
        ...run("reply"),
        // Without a key a start by hand is another run, whose failures are its own.
        `if ${others} > probe_others { probe_fails_otherwise = true; }`,
        "for i in 1..=3 {",
        `  if ${spent} > probe_was {`,
        `    probe_was = ${spent};`,
        "    probe_dead = tasks.dead.size;",
        ...run("again").map((l) => `    ${l}`),
        `    let is_another = ${spent} == probe_was or tasks.dead.size > probe_dead;`,
        "    if is_another { probe_is_another = true; }",
        `    if not is_another and ${others} > probe_others { probe_fails_otherwise = true; }`,
        "    probe_is_by_hand = true;",
        "  }",
        "}",
        `if ${spent} > probe_was { probe_is_over = true; }`,
      ];
    });
    const world = statesOf(asked).map((s) => `${s} = {${s}}\\n`);
    return `@given(Losing())
@cases(
${["", ...plans].map((p) => `  "${p}" -> "",`).join("\n")}
)
test probe_${w}(probe_plan: Text) -> Text = {
  http.reply(200, body: probe_plan);
  var probe_was = 0;
  var probe_dead = 0;
  var probe_others = 0;
  var probe_is_another = false;
  var probe_is_by_hand = false;
  var probe_is_over = false;
  var probe_fails_otherwise = false;
  ${runs.join("\n  ")}
  let probe_calls = probe_answered(http.calls, plan: probe_plan);
  return "{probe_is_another} {probe_is_by_hand} {probe_is_over} {probe_fails_otherwise} {http.calls.size}\\n${world.join("")}{probe_calls}";
}`;
  });
  return `${asked}${PRETEND}\n${tests.join("\n\n")}\n`;
}

/** What one run says of itself, and the world that it left. */
type Run = { isAnother: boolean; isByHand: boolean; isOver: boolean; failsOtherwise: boolean; calls: number; world: string };

function runOf(found: string): Run {
  const text = JSON.parse(
    found.replace(/\\u\{([0-9a-f]+)\}/g, (_, hex: string) => JSON.stringify(String.fromCodePoint(Number.parseInt(hex, 16))).slice(1, -1)),
  );
  const at = text.indexOf("\n");
  const [isAnother, isByHand, isOver, failsOtherwise, calls] = text.slice(0, at).split(" ");
  const is = (x: string) => x === "true";
  return {
    isAnother: is(isAnother),
    isByHand: is(isByHand),
    isOver: is(isOver),
    failsOtherwise: is(failsOtherwise),
    calls: Number(calls),
    // The engine numbers its runs, and `run.key` is that number: a lost answer moves those of the runs that begin later.
    world: text.slice(at + 1).replace(/#\d+-/g, "#-"),
  };
}

/** What differs, `undefined` for nothing. */
function kindOf(whole: string, failed: string): Kind | undefined {
  if (whole === failed) return undefined;
  const [states, calls] = [whole, failed].map((world) => {
    const at = world.lastIndexOf("\n");
    return [world.slice(0, at), world.slice(at + 1)] as const;
  }) as [readonly [string, string], readonly [string, string]];
  if (states[0] !== calls[0]) return "state";
  const meant = (list: string) =>
    [...new Set((JSON.parse(list) as string[]).map((c) => c.replace(/ ~ .* Map\(/, " Map(")))].sort().join("\n");
  return meant(states[1]) === meant(calls[1]) ? "text" : "call";
}

const worse = (a: Red, b: Red): number => KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind) || Number(a.isByHand) - Number(b.isByHand);

/** Holds the runs that lose answers against the one that loses none, in each world. */
export async function tried(ask: Ask, shop: Shop, plans = plansOf(triesOf(shop)), worlds = WORLDS): Promise<Said> {
  const reply: Reply = JSON.parse(await ask(probed(shop, worlds, plans)));
  const error = reply.diagnostics.find((d) => d.severity === "error");
  if (error !== undefined) return { broken: `${error.code} ${error.message}` };
  const runs: Run[][] = worlds.map(() => []);
  for (const c of reply.result.checks ?? []) {
    const m = /probe_(\d+) case\[(\d+)\]$/.exec(c.check);
    if (m === null) continue;
    const d = reply.diagnostics[c.diagnostic ?? -1];
    if (d?.code !== "F-CASE" || d.found === undefined) return { broken: `${c.check}: ${d?.code} ${d?.message}` };
    (runs[Number(m[1])] as Run[])[Number(m[2])] = runOf(d.found);
  }
  const reds: Red[] = [];
  const wholes: string[] = [];
  let asked = 0;
  for (const [world, [whole, ...failed]] of runs.entries()) {
    if (whole === undefined) return { broken: `nothing was said of world ${world}` };
    wholes.push(whole.world);
    if (whole.isOver || whole.isByHand) continue;
    for (const [i, run] of failed.entries()) {
      const plan = plans[i] as Plan;
      // A plan that names calls behind the last is the run that loses none.
      if (run.calls <= plan.indexOf(LOST) / 2) continue;
      const red = { world, plan, isByHand: run.isByHand, whole: whole.world, failed: run.world };
      if (run.isOver || run.isAnother) {
        if (run.failsOtherwise) reds.push({ ...red, isByHand: false, kind: "never ends" });
        continue;
      }
      asked++;
      const kind = kindOf(whole.world, run.world);
      if (kind !== undefined) reds.push({ ...red, kind });
    }
  }
  const [red] = reds.sort(worse);
  return { asked, wholes, ...(red === undefined ? {} : { red }) };
}

/** The same red, asked alone. */
export async function again(ask: Ask, shop: Shop, red: Red): Promise<Red | undefined> {
  const said = await tried(ask, shop, [red.plan], [WORLDS[red.world] as string[]]);
  if ("broken" in said || said.red === undefined) return undefined;
  const { kind, isByHand, whole, failed } = said.red;
  return kind === red.kind && isByHand === red.isByHand ? { ...red, whole, failed } : undefined;
}

const ends = (body: Stmt[] = []): boolean =>
  body.some((s) => /^(return|fail )/.test(s.head) || / else fail /.test(s.head) || ends(s.body) || ends(s.other));
/** Whether each pass is known by its item: it only asks, or does steps with a key. */
const isKeyed = (body: Stmt[]): boolean => body.every((s) => /^(http\.call|\w+_(nr|once)|booked)\(/.test(s.head));

/**
 * The body without one way through it: without what an arm does, unless it goes home, and without all that stands behind one
 * that may. `isSame`: only where the run that lost none has not gone there, which it shows by leaving the same world without
 * it. Of a loop whose passes are known by their items, one that only the next try makes may be it.
 */
function* withoutAWay(body: Stmt[]): Generator<{ body: Stmt[]; isSame: boolean }> {
  for (const [i, s] of body.entries()) {
    if (s.body === undefined) continue;
    const put = (of: Partial<Stmt>): Stmt[] => body.with(i, { ...s, ...of });
    if (ends([s])) yield { body: body.slice(0, i + 1), isSame: true };
    if (!ends(s.body)) {
      const isOneOfMore = s.other !== undefined || s.head.endsWith("=>");
      yield { body: isOneOfMore ? put({ body: [] }) : body.toSpliced(i, 1), isSame: !(s.head.startsWith("for ") && isKeyed(s.body)) };
    }
    if (s.other !== undefined && !ends(s.other)) yield { body: body.with(i, { head: s.head, body: s.body }), isSame: true };
    for (const less of withoutAWay(s.body)) yield { ...less, body: put({ body: less.body }) };
    for (const less of withoutAWay(s.other ?? [])) yield { ...less, body: put({ other: less.body }) };
  }
}

/** The kinds that docs/decisions/023 names at its end, and what somebody has to look at to be sure that one is of its kind. */
export const UNCLAIMED = {
  beside: [
    "a run beside this one",
    "that nothing but the started task or the listener is in the way: called instead, or left out, it is right",
  ],
  way: [
    "a way, or a pass of a loop, that the next try alone takes",
    "that the first try did not go there, and that nothing done twice makes the difference",
  ],
  called: ["a failure, in what is called, for what a step took away", "that a step does take it away, and that it did so once"],
  looks: [
    "a task without `@retry` that asks outside for nothing but an answer, and is started again after a failure",
    "that `settle` has no `@retry`, and that each call that it comes to is a `Get`",
  ],
  whole: ["a number made of a whole state, saved with a record of it", "that the record is read, changed by `with` and put back"],
} as const;
export type Unclaimed = keyof typeof UNCLAIMED;

const changed = (body: Stmt[], change: (head: string) => string | undefined): Stmt[] =>
  body.flatMap((s) => {
    const head = change(s.head);
    if (head === undefined) return [];
    return [{ head, ...(s.body && { body: changed(s.body, change) }), ...(s.other && { other: changed(s.other, change) }) }];
  });
const everywhere = (shop: Shop, change: (head: string) => string | undefined): Shop => ({
  ...shop,
  tasks: shop.tasks.map((t) => ({ ...t, body: changed(t.body, change) })),
});

const GUARD = /(\w+)(\[order\] else |\.get\(order\) \{ .* none => )fail Gone/;
/** Goes on with what stands there for nobody. */
const open = (text: string): string => text.replace(GUARD, (_, p, on) => `${p}${on}${noneOf(p)}`);
const opened = (body: Stmt[]): Stmt[] => changed(body, (head) => (head === "fail Gone;" ? undefined : open(head)));

const asksFirst = (note: string): boolean => note.startsWith("@guard(");

/** The shop whose `settle` has no guard of its own, by a note or in its body. */
const unguarded = (shop: Shop): Shop => ({
  ...shop,
  tasks: shop.tasks.map((t) => (t.name === "settle" ? { ...t, notes: t.notes.filter((n) => !asksFirst(n)), body: opened(t.body) } : t)),
});

/**
 * The shop in which nothing that is called fails either where nothing stands: a function, another task, by its guard too, a
 * step that sets a field. The guard of a step stays: the check does look at that.
 */
const forgiving = (shop: Shop): Shop => ({
  ...shop,
  decls: new Map(
    [...shop.decls].map(([name, text]) => {
      const sets = /(?<= = \{ )((orders|bills)\[order\]\.[^;]*;)(?= \}$)/;
      return [name, open(text).replace("@fails(Gone)\n", "").replace(sets, "if order in $2 { $1 }")];
    }),
  ),
  tasks: shop.tasks.map((t) => ({ ...t, notes: t.notes.filter((n) => !asksFirst(n)), body: opened(t.body) })),
});

/** The shop without a run beside `settle`: a task is called and not started, and nobody listens. The same one when it has none. */
export const alone = (shop: Shop): Shop =>
  everywhere(shop, (head) => (head.startsWith("tell_") ? undefined : head.replace(/^(part\d+)\.start\(/, "$1(")));

/**
 * Of a red one that is cut down: why the check does not claim to see it, `undefined` when it does. The other two that the
 * decision names are not drawn: a task with neither a key nor `@retry`, and other arguments in a start by hand.
 */
export async function unclaimed(ask: Ask, shop: Shop, red: Red): Promise<Unclaimed | undefined> {
  if (textOf(alone(shop)) !== textOf(shop)) return "beside";
  const isRetried = shop.tasks.some((t) => t.name === "settle" && t.notes.some((n) => n.startsWith("@retry(")));
  if (red.isByHand && !isRetried && !textOf(shop).includes("body: ")) return "looks";
  /** What the same loss does to another shop. Nothing is known of one that is no program, or no longer makes the call that loses its answer. */
  const lost = async (other: Shop) => {
    const said = await tried(ask, other, [red.plan], [WORLDS[red.world] as string[]]);
    return "broken" in said || (said.asked === 0 && said.red === undefined) ? undefined : said;
  };
  if (red.kind === "never ends") {
    // Without a guard of its own it fails still, and no more where what it calls takes nothing for an answer.
    const ends = async (other: Shop): Promise<boolean | undefined> => {
      const said = await lost(other);
      return said && said.red?.kind !== "never ends";
    };
    if ((await ends(unguarded(shop))) === false && (await ends(forgiving(shop))) === true) return "called";
  }
  const without = async (less: Shop): Promise<string | undefined> => {
    const said = await lost(less);
    return (said?.red ?? { kind: "text" }).kind === "text" ? said?.wholes[0] : undefined;
  };
  const steady = everywhere(shop, (head) =>
    head.replace(/\b(\w+)\.(size|values\.sum\(\))/g, (all, of) => (shop.places.includes(of) ? "3" : all)),
  );
  if (textOf(shop).includes(".with(") && textOf(steady) !== textOf(shop) && (await without(steady)) !== undefined) return "whole";
  for (const [t, task] of shop.tasks.entries()) {
    for (const { body, isSame } of withoutAWay(task.body)) {
      const whole = await without({ ...shop, tasks: shop.tasks.with(t, { ...task, body }) });
      if (whole !== undefined && (!isSame || whole === red.whole)) return "way";
    }
  }
  return undefined;
}
