// Asks every printed program the same questions and holds the answers against vectors/ and against each other.
// bun scripts/parity.ts [--only cpp,rust] [--deep]

import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { asked as askedOf } from "../../../scripts/lib/asked.ts";
import { programs } from "../poc.json";

const root = resolve(import.meta.dir, "..");
type Name = keyof typeof programs;

/** The largest count a program is asked for in the gate, and with --deep. Its speed decides, so this is where it stands. */
const most: Readonly<Record<Name, { readonly gate: number; readonly deep: number }>> = {
  cpp: { gate: 700_000, deep: 16_000_000 },
  rust: { gate: 700_000, deep: 16_000_000 },
  bun: { gate: 9_000, deep: 100_000 },
  ruby: { gate: 9_000, deep: 10_000 },
};

/** Where nobody outside says what is best: the four must agree. */
const puzzles = [
  ["2", "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4"],
  ["1", "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1"],
  ["2", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"],
  ["1", "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10"],
  ["3", "4k3/P6p/8/8/8/8/p6P/4K3 w - - 0 1"],
] as const;
/** Moves of the game the programs play against each other, each on the store the one before it left. */
const together = 12;

interface Answer {
  readonly out: string;
  readonly err: string;
  readonly exit: number | null;
}

async function run(name: Name, cwd: string, ...args: readonly string[]): Promise<Answer> {
  const child = Bun.spawn([join(root, programs[name]), ...args], { cwd, stdout: "pipe", stderr: "pipe" });
  const [out, err] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text()]);
  await child.exited;
  return { out: out.trimEnd(), err: err.trimEnd(), exit: child.exitCode };
}

const lastLine = (a: Answer) => (a.exit === 0 ? (a.out.split("\n").at(-1) ?? "") : `exit ${a.exit}: ${a.err}`);

/** The lines of a table, split at tabs; `#` begins a comment. */
function table(file: string): string[][] {
  const lines = readFileSync(join(root, "vectors", file), "utf8").split("\n");
  return lines.filter((l) => l !== "" && !l.startsWith("#")).map((l) => l.split("\t"));
}

/** Runs the jobs, as many at once as there are cores. */
async function all<T>(jobs: readonly (() => Promise<T>)[]): Promise<T[]> {
  const results: T[] = [];
  const waiting = jobs.entries();
  const worker = async () => {
    for (const [i, job] of waiting) results[i] = await job();
  };
  await Promise.all(Array.from({ length: cpus().length }, worker));
  return results;
}

function inFolder<T>(work: (dir: string) => Promise<T>): Promise<T> {
  const dir = mkdtempSync(join(tmpdir(), "chess-"));
  return work(dir).finally(() => rmSync(dir, { recursive: true }));
}

const { values } = parseArgs({ options: { only: { type: "string" }, deep: { type: "boolean", default: false } } });
const names = (values.only?.split(",") ?? Object.keys(programs)) as Name[];
for (const name of names) {
  if (!existsSync(join(root, programs[name] ?? ""))) throw new Error(`${name} is not built: bin/check apps builds it`);
}

let wrong = 0;
let questions = 0;
function report(what: string, bad: readonly string[], asked: number): void {
  if (asked === 0) throw new Error(`${what}: nothing was asked`);
  questions += asked;
  wrong += bad.length;
  console.log(`  ${bad.length === 0 ? "✔" : "✗"} ${what}: ${asked - bad.length} of ${asked}`);
  for (const b of bad) console.log(`    ${b}`);
}

/** The numbers of ways to move, as deep as each program can in the time there is. */
const counts = table("perft.tsv").map(([name = "", depth = "", count = "", fen = ""]) => ({ name, depth, count, fen }));
const asked = names.flatMap((name) => {
  const limit = most[name][values.deep ? "deep" : "gate"];
  return counts.filter((c) => Number(c.count) <= limit).map((c) => ({ ...c, by: name }));
});
const answers = await all(
  asked.map((q) => () => inFolder((dir) => run(q.by, dir, "count", q.depth, "--from", q.fen).then(lastLine))),
);
for (const name of names) {
  const bad = asked.flatMap((q, i) =>
    q.by !== name || answers[i] === q.count ? [] : [`${q.name} ${q.depth}: ${q.count} expected, got ${answers[i]}`],
  );
  report(`${name} counts the ways to move`, bad, asked.filter((q) => q.by === name).length);
}

/** The games of the books, a move by each program in turn on one store: every move is understood as it is printed there,
 * the game ends as it did, and the score comes out word for word. */
const games = table("games.tsv").map(([name = "", end = "", score = ""]) => ({ name, end, score }));
const turn = (n: number) => names[n % names.length] as Name;
const quickest = names.toSorted((a, b) => most[b].gate - most[a].gate)[0] as Name;
const ends = await all(
  games.map(
    (g, shift) => () =>
      inFolder(async (dir) => {
        let last: Answer = { out: "", err: "", exit: null };
        for (const [i, move] of g.score.split(" ").entries()) last = await run(turn(i + shift), dir, "play", move);
        const score = (await run(turn(shift), dir, "score")).out.replaceAll(/^\d+\.+ /gm, "").replaceAll("\n", " ");
        return { end: lastLine(last), score };
      }),
  ),
);
report(
  "games of the books, played by turns",
  games.flatMap((g, i) =>
    ends[i]?.end === g.end && ends[i]?.score === g.score ? [] : [`${g.name}: ${JSON.stringify(ends[i])}`],
  ),
  games.length,
);

/** Positions with every move there is in them, as another program lists them. The quickest is asked all, the others share. */
const standing: Readonly<Record<string, RegExp>> = {
  open: /^(white|black) (to move|is in check)$/,
  mate: /^checkmate, (white|black) wins$/,
  stalemate: /^draw: stalemate$/,
  dead: /^draw: neither side can mate$/,
};
const positions = table("positions.tsv").map(([stands = "", fen = "", moves = ""]) => ({ stands, fen, moves }));
const looked = positions.flatMap((p, i) => [...new Set([quickest, turn(i)])].map((by) => ({ ...p, by })));
const lists = await all(looked.map((p) => () => inFolder((dir) => run(p.by, dir, "moves", "--from", p.fen))));
report(
  "positions: every move there is and no other, both ways of writing it",
  looked.flatMap((p, i) => {
    const [stands = "", ...moves] = (lists[i]?.out ?? "").split("\n");
    const got = moves
      .map((m) => m.replace(" ", "="))
      .sort()
      .join(" ");
    return standing[p.stands]?.test(stands) && got === p.moves ? [] : [`${p.by} ${p.fen}: ${stands}, ${got}`];
  }),
  looked.length,
);

const chosen = await all(
  puzzles.map(
    ([depth, fen]) =>
      async () =>
        await inFolder((dir) =>
          Promise.all(names.map((n) => run(n, dir, "best", depth, "--from", fen).then(lastLine))),
        ),
  ),
);
report(
  "all choose the same move and weigh it alike",
  chosen.flatMap((c, i) =>
    new Set(c).size === 1 ? [] : [`${puzzles[i]?.[1]}: ${names.map((n, k) => `${n} ${c[k]}`)}`],
  ),
  puzzles.length,
);

/** One game on one store, a move by each program in turn; the same game by each program alone must read the same. */
const played = await all(
  [names, ...names.map((n) => [n])].map(
    (turns) => () =>
      inFolder(async (dir) => {
        const said: string[] = [];
        for (let i = 0; i < together; i++) {
          const by = turns[i % turns.length] as Name;
          const answer = await run(by, dir, "answer", "--depth", "1");
          said.push(answer.exit === 0 ? answer.out : `${by}: exit ${answer.exit}, ${answer.err}`);
        }
        return said.join("\n");
      }),
  ),
);
report(
  `a game of ${together} moves, by turns on one store and by each alone`,
  played.flatMap((p, i) => (p === played[0] && !p.includes("exit") ? [] : [`${names[i - 1] ?? "by turns"}\n${p}`])),
  played.length,
);

askedOf(questions, "questions");
process.exit(wrong === 0 ? 0 : 1);
