// Four servers, one in each language, agree on one log: bun scripts/run.ts [--seed <n>] [--pace <ms>] [--check]
//   --check   prints little, then asks every backend all that any server was asked: the answers must be the same
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { asked } from "../../../scripts/lib/asked.ts";
import poc from "../poc.json";
import { Cluster, readState } from "./lib/live.ts";
import { POC } from "./lib/mistakes.ts";
import { type Life, Server } from "./lib/server.ts";

const { values } = parseArgs({
  options: { seed: { type: "string", default: "1" }, pace: { type: "string", default: "0" }, check: { type: "boolean", default: false } },
});
const backends = Object.entries(poc.programs).map(([name, path]) => ({ name, path: join(POC, path) }));
const names = ["", ...backends.map((b) => b.name)];

/** Asks a new process of `program` what a server was asked in each of its lives; the first answer that differs, or null. */
async function again(program: string, lives: Life[]): Promise<string | null> {
  const dir = mkdtempSync(join(tmpdir(), "raft-again-"));
  const server = new Server(program, join(dir, "store.json"));
  try {
    for (const life of lives) {
      server.start();
      for (const { line, answer } of life) {
        const got = await server.ask(line);
        if (!Bun.deepEquals(got, answer)) return `${line}\nwant ${JSON.stringify(answer)}\ngot  ${JSON.stringify(got)}`;
      }
      await server.end();
    }
    return null;
  } finally {
    await server.kill();
    rmSync(dir, { recursive: true });
  }
}

/** A state in a line of a terminal: the entries that are not committed yet stand after the bar. */
function short(state: string): string {
  const { role, term, committed, log } = readState(state);
  if (log.length === 0) return state;
  const known = log.slice(Math.max(0, committed - 3), committed).join(" ");
  return `${role.padEnd(9)} term ${term}  ${String(committed).padStart(2)} committed, … ${known} | ${log.slice(committed).join(" ")}`.trimEnd();
}

const say = (turn: number, no: number | null, what: string): void => {
  const who = no === null ? "" : `S${no} ${names[no]}`;
  if (!values.check) console.log(`${String(turn).padStart(4)}  ${who.padEnd(8)}  ${short(what)}`);
};
const cluster = await Cluster.of(
  backends.map((b) => b.path),
  Number(values.seed),
  say,
);
const logs = await cluster.run(Number(values.pace));
const lives = [...cluster.servers.values()].map((s) => s.lives);
await cluster.end();
const { term, log } = readState(logs[0] ?? "");
console.log(`${logs.length} servers (${names.slice(1).join(", ")}) agree on ${log.length} entries in term ${term}: ${log.join(" ")}`);

if (values.check) {
  const lines = lives.flat(2).length;
  const bad = await Promise.all(
    backends.flatMap((b) =>
      lives.map(async (l, i) => {
        const differs = await again(b.path, l);
        return differs === null ? [] : [`${b.name} does not answer as S${i + 1}, ${names[i + 1]}, did: ${differs}`];
      }),
    ),
  );
  for (const line of bad.flat()) console.error(line);
  if (bad.flat().length > 0) process.exit(1);
  console.log(`each backend gives the same answers to all ${lines} lines`);
  asked(lines, "lines of the servers");
}
