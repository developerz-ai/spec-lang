// Asks a binary of the toolchain for what it promises: its options, and the keys of `--json` in every answer of every verb.
// A key counts once a question here shows it, so a test holds the keys that the sources set against what is shown.
import { appendFileSync, cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { beside, commit } from "../corpus/beside.ts";
import { Pool } from "../corpus/pool.ts";
import { capture, RUN_LIMITS } from "../corpus/process.ts";
import { type Decl, declares, written as inFull, questions } from "../corpus/verbs.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { options, ownCommands, ownFlags, type Promises, sorted, written } from "./promises.ts";
import { formOf, forms, isObject, type Json, type Seen, see, shown } from "./replies.ts";

/** Asked all that src/bin/same asks. The fewest that show what every program of the corpus and of golden/ shows together. */
const PROGRAMS = [
  ...["app-parcels", "app-without-store", "draws-of-patterns", "f02-sums", "f26-state-ownership", "holes-in-lambdas"],
  ...["laws-given-a-world", "laws-over-two-traces-in-a-world", "laws-that-stop", "notes-budgets", "runs-of-a-check"],
  ...["vocab-infra-cluster", "vocab-remembers", "world-faults"],
].map((name) => `src/corpus/${name}`);
const GOLDEN = [
  ...["E-ACCESS-MISSING/app", "E-CLAIM-POST/old-without-a-value", "E-CLAIM-PRE/prove-a-call-that-owes", "E-LABEL-FLOW/tenant-stop"],
  ...[
    "E-NOTE-PLACE/cases-on-rule",
    "E-PENDING/a-task-nobody-waits-for",
    "E-RUNTIME/recursion",
    "E-VACUOUS/nobody-came",
    "F-LAW/prove-a-law-that-is-missing",
    "F-TEST/what-an-assert-saw",
  ],
  ...["W-LINT-FAIL-UNUSED/divisor", "W-LINT-UNUSED-DECL/state-read-by-a-law"],
].map((name) => `src/golden/${name}`);

const SUMS = "src/corpus/f02-sums";
const DIR = "tmp/promises";
/** No place to keep a result in, and one: with it a check that fails again says so, and printed checks are built. */
const ALONE = { SPEC_LANG_CACHE: "", XDG_CACHE_HOME: "", HOME: "" };
const KEEPS = { ...ALONE, SPEC_LANG_CACHE: join(ROOT, DIR, "cache") };

/** Small programs: one to change, two with a law that is false, of which one is about somebody, and one that is well; the start of a law that another leaves no world for. */
const TOYS = {
  shop: `type Card = Plain | Gift(to: Text);

state cards: List[Card] = [];

fn price(n: 0..=9) -> Int = n * 3;

fn says(c: Card) -> Text = match c {
  Plain => "plain";
  _ => "a gift";
}

fn open(n: Int) -> Int = ?open;

@cases(1 -> 1, 2 -> 4)
fn square(n: Int) -> Int = ?square;

@uses(cards.write)
@guard(cards.size < 3 else Full)
pub rule buy(c: Card) = { cards.push(c); }

test one = {
  buy(Plain);
  assert price(cards.size) == 3 and says(Plain) == "plain";
}
`,
  tank: `state level: Int = 0;

@uses(level.write)
pub rule fill(n: 1..=9) = { level = level + n; }

law low(t: Trace[fill]) = t.states.all(it.level < 12);
`,
  hall: `state rows: List[Int] = [];

@uses(rows.write)
pub rule up() = { rows.push(0); }

pub rule native() = foreign c "native";

law is_long(t: Trace[up]) = t.states.all(it.rows.size >= 50);

law keyed(t: Trace[up]) = t.steps.all(it.after.rows.size == it.before.rows.size + 1);
`,
  door: `@pii
state inside: List[Text] = [];

@uses(inside.write)
pub rule enter(@pii name: Text) = { inside.push(name); }

law empty(t: Trace[enter]) = t.states.all(it.inside.size < 2);
`,
  payer: `@uses(bank.ask)
handler bank {
  @uses(bank.ask)
  @fails(Lost)
  task ask() -> Bool;

  test says(yes: Bool);
}

handler Teller(said: mut List[Bool] = []) = {
  bank.ask() -> said.last else true;
  bank.says(yes) -> said.push(yes);
}

state paid: 0..=1 = 0;

rule pay() = { paid = 1; }

@assume("to ask twice does no harm")
task settle() = {
  let yes = bank.ask() else false;
  if yes { pay(); }
}

law stays_paid(t: Trace[settle]) = t.steps.all(it.before.paid <= it.after.paid);
`,
  till: `state sum: Int = 0;

@uses(sum.write)
pub rule put(n: 1..=9) = { sum = sum + n; }

@cases(1 -> 2)
fn twice(n: Int) -> Int = n * 2;

test one = {
  put(3);
  assert sum == 3 and twice(2) == 4;
}
`,
};
type Toy = (of: keyof typeof TOYS) => string;

type Reply = { [key: string]: Json };
type Ask = (args: string[], env?: Record<string, string>) => Promise<Reply | undefined>;

/**
 * What there is to ask that `same` does not: the modes of a verb, and what a program has to be changed for. Each with the form
 * of the answer it is here for: one that says something else shows nothing, so it is an error.
 */
function others(toy: Toy): [form: string, ...args: string[]][] {
  const shop = toy("shop");
  const edit = (...args: string[]) => ["edit", shop, "--dry-run", ...args];
  return [
    ["doctor", "doctor", "src/corpus/app-store"],
    ["test", "test", toy("door")],
    ["explain", "explain"],
    ["explain", "explain", "1"],
    ["explain", "explain", "@guard"],
    ["explain", "explain", "E-CASE"],
    ["run", "run", SUMS, "area(Dot)"],
    ["run", "run", shop, "buy(Plain); cards"],
    ["test", "test", SUMS, "--stream"],
    ["test", "test", toy("tank"), "--stream"],
    ["test", "test", "src/golden/F-CASE/refusal", "--fail-fast"],
    ["test", "test", toy("hall")],
    ["test", "test", toy("payer")],
    ["test --find", "test", toy("hall"), "--find", "t.states.last.rows.size == 2"],
    ["test --find", "test", toy("till"), "--find", "t.states.last.sum == 11"],
    ["test --find", "test", toy("till"), "--find", "t.states.last.sum < 0", "--traces", "5"],
    ["test", "test", SUMS, "sums.area"],
    ["test", "test", SUMS, "--on", "ts"],
    ["view <decl>", "view", shop, "shop.buy"],
    ["view <decl>", "view", "src/golden/B-FOREIGN/every-check", "main.bit"],
    ["a question without an answer", "view", shop, "nowhere"],
    ["view --as", "view", shop, "--as", "pseudo"],
    ["edges", "edges", "src/corpus/vocab-own-kind", "hall.seats.up"],
    ["build", "build", "src/corpus/app-store", "--app", "ShelfBun", "--out", `${DIR}/app`],
    ["build", "build", "src/corpus/app-without-store", "--app", "TallyBun", "--out", `${DIR}/forgets`],
    ["build", "build", "src/corpus/app-seats", "--app", "SeatsBun", "--out", `${DIR}/serves`],
    ["build", "build", SUMS, "--target", "ts", "--tests", "--out", `${DIR}/tests`],
    ["bench", "bench", SUMS, "--target", "ts", "--times", "1", "--out", `${DIR}/bench`],
    ["edit", ...edit("--remove", "shop.one")],
    ["edit, refused", ...edit("--replace", "shop.price", "--with", "")],
    ["edit, refused", ...edit("--remove", "shop.none")],
    ["edit, refused", ...edit("--replace", "shop.price", "--with", "fn price(n: 0..=9) -> Int = n * 4;", "--base", "i:000000000000")],
    ["edit", ...edit("--replace", "shop.Card", "--with", "type Card = Plain | Gift(to: Text) | Lost;")],
    ["fill", "fill", shop],
    ["fill <hole>", "fill", shop, "open"],
    ["fill <hole>", "fill", shop, "square"],
    ["fill <hole>", "fill", toy("shop"), "square", "--write", "1"],
    ["laws --write", "laws", toy("till"), "--write", "1"],
  ];
}

/** Questions in turn: a case that fails is kept, fails again and is replayed; a commit says why something is weaker, and beside it is what is not. */
async function inTurn(toy: Toy, ask: Ask): Promise<void> {
  const tank = toy("tank");
  const found = await ask(["test", tank], KEEPS);
  writeFileSync(join(ROOT, tank, "tank.slg"), TOYS.tank.replace("< 12", "< 11"));
  // Behind a name that is no place for a source: it is not read, and that is said.
  mkdirSync(join(ROOT, tank, "out"));
  writeFileSync(join(ROOT, tank, "out/other.slg"), TOYS.till);
  await ask(["test", tank], KEEPS);
  const [, handle] = /"replay":"([^"]+)"/.exec(JSON.stringify(found)) ?? [];
  if (handle === undefined) throw new Error("no counterexample can be replayed");
  await ask(["test", tank, "--replay", handle], KEEPS);

  const till = toy("till");
  const other = toy("till");
  writeFileSync(join(ROOT, other, "till.slg"), TOYS.till.replace("n * 2", "n * 3"));
  await ask(["diff", till, other, "--story"], KEEPS);
  const file = join(ROOT, till, "till.slg");
  // Beside what is weaker: a rule that writes more, a body that nobody can ask, a guard that refuses more, one that lets one in and refuses another, a name that `edit`
  // gives and one that it does not, and what only reads otherwise.
  const rest = `
state last: Int = 0;

fn count[T](all: List[T]) -> Int = all.size;

fn half(n: Int) -> Int = n.div(2, floor);

fn third(n: Int) -> Int = n.div(3, floor);

fn next(n: Int) -> Int = n + 1;

@guard(n < 9 else Full)
@uses(last.write)
rule fill(n: 1..=9) = { last = n; }

@guard(n != 3 else Taken)
@uses(last.write)
rule pick(n: 1..=9) = { last = n; }
`;
  writeFileSync(file, TOYS.till + rest);
  commit(join(ROOT, till));
  const less = TOYS.till.replace("@cases(1 -> 2)\n", "").replace("@uses(", "@uses(last.write, ").replace("sum + n;", "sum + n; last = n;");
  const changes = [
    ["all.size", "all.size + 1"],
    ["half", "halved"],
    ["n + 1", "1 + n"],
    ["n < 9", "n < 5"],
    ["n != 3", "n != 4"],
  ] as const;
  writeFileSync(file, less + changes.reduce((text, [was, is]) => text.replace(was, is), rest));
  await ask(["edit", till, "--rename", "till.third", "--to", "part"], KEEPS);
  commit(join(ROOT, till), "Less is asked\n\nWeakens: till.twice: the test asks it\nWeakens: till.none: there is no such name");
  await ask(["land", "HEAD~1", till], KEEPS);
  // Red before the change too, and the disk is not what the last commit has.
  writeFileSync(file, TOYS.till.replace("sum == 3", "sum == 4"));
  commit(join(ROOT, till));
  writeFileSync(file, `${TOYS.till.replace("sum == 3", "sum == 4")}\nfn next(n: Int) -> Int = n + 1;\n`);
  await ask(["land", "HEAD", till], KEEPS);
}

/** A program below a `libs` folder with a `cli` that is not the toolchain's. */
async function besideItsOwnLibrary(ask: Ask): Promise<void> {
  const [app, cli] = [`${DIR}/own/app`, `${DIR}/own/libs/cli`];
  cpSync(join(ROOT, "src/corpus/app-without-store"), join(ROOT, app), { recursive: true });
  cpSync(join(ROOT, "libs/cli"), join(ROOT, cli), { recursive: true });
  appendFileSync(join(ROOT, cli, "vocab.slg"), "// Another one.\n");
  await ask(["test", app]);
  await ask(["build", app, "--app", "TallyBun", "--out", `${DIR}/own/out`]);
}

/** All that this binary promises, and every key it was seen to say, promised or not. */
export async function promises(binary: string, version: string): Promise<{ now: Promises; keys: Set<string> }> {
  const seen: Seen = new Map();
  const say = async (args: string[], env: Record<string, string>): Promise<Reply | undefined> => {
    const { out, ended, err } = await capture([binary, ...args, "--json"], RUN_LIMITS, env);
    if (ended !== undefined) throw new Error(`${args.join(" ")}: ${err.trim()}`);
    const lines = out.split("\n").filter((line) => line.startsWith("{"));
    if (lines.length === 0) throw new Error(`${args.join(" ")}: no answer: ${err.trim()}`);
    const replies = lines.map((line) => JSON.parse(line) as Reply);
    for (const reply of replies) see(seen, args[0] ?? "", reply);
    return replies.at(-1);
  };
  const pool = new Pool(availableParallelism());
  const print = async (...args: string[]) => (await capture([binary, ...args], RUN_LIMITS, ALONE)).out;
  const commands = options(await print("completions", "fish"), ownCommands(await print("--help")));
  const helps = await Promise.all(Object.keys(commands).map((command) => pool.run(0, () => print("help", command))));
  // `say` sets the first; the others are no part of what is promised, nor is what an answer has for them.
  const left = ["--json", ...helps.flatMap(ownFlags)];
  const ask: Ask = (args, env = ALONE) =>
    pool.run(0, () =>
      say(
        args.filter((a) => !left.includes(a)),
        env,
      ),
    );

  rmSync(join(ROOT, DIR), { recursive: true, force: true });
  const files = treeFiles();
  let copies = 0;
  // Each time another copy: some questions write into it, and all are asked at once.
  const toy: Toy = (of) => {
    const dir = `${DIR}/${of}-${++copies}`;
    mkdirSync(join(ROOT, dir), { recursive: true });
    writeFileSync(join(ROOT, dir, `${of}.slg`), TOYS[of]);
    return dir;
  };
  await Promise.all([
    ...[...PROGRAMS, ...GOLDEN].map(async (program) => {
      const [{ decls = [] }, { holes = [] }] = [await ask(declares(program).args), await ask(["fill", program])].map(
        (reply) => (reply?.result ?? {}) as { decls?: Decl[]; holes?: { name: string }[] },
      ) as [{ decls?: Decl[] }, { holes?: { name: string }[] }];
      const made = beside(`${DIR}/beside`, program, files, decls);
      const all = questions(
        program,
        decls,
        holes.map((h) => h.name),
        made,
      );
      const inJson = all.map(({ args }) => args).filter((args) => args.includes("--json") && args[0] !== "lir");
      await Promise.all([...inJson, ...decls.slice(0, 1).map((d) => inFull(program, d.decl).args)].map((args) => ask(args)));
    }),
    ...others(toy).map(async ([form, ...args]) => {
      const { result } = (await ask(args, KEEPS)) ?? {};
      const got = isObject(result) ? formOf(args[0] ?? "", result) : args[0];
      if (got !== form) throw new Error(`${args.join(" ")}: meant to show \`${form}\`, and it answers with \`${got}\``);
    }),
    inTurn(toy, ask),
    besideItsOwnLibrary(ask),
    // Where there is no compiler it says what is lacking.
    ask(["doctor"], { ...ALONE, PATH: "" }),
  ]);
  // No shell completes these, so each is tried: one that is not known ends with 2.
  const known = async (...args: string[]) => (await capture([binary, ...args], RUN_LIMITS, ALONE)).code === 0;
  const tried = [
    ...["--help", "-h", "--version", "-V"].map((flag) => [flag]),
    ...Object.keys(commands).flatMap((of) => [
      [of, "--help"],
      [of, "-h"],
    ]),
  ];
  await Promise.all(
    tried.map(async (args) => {
      const [flag = "", of = "spec-lang"] = args.toReversed();
      if (await pool.run(0, () => known(...args))) commands[of] = { ...commands[of], [flag]: "nothing" };
    }),
  );
  return {
    now: {
      version,
      ...written(),
      options: sorted(Object.entries(commands).map(([of, own]) => [of, sorted(Object.entries(own))])),
      replies: forms(seen),
    },
    keys: shown(seen),
  };
}
