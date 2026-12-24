// The pull request loop: push, wait, fix what is red, answer the review, push. Usage: bin/pr --help
import { parseArgs } from "node:util";
import { gateOf } from "../gate/again.ts";
import { times } from "../gate/times.ts";
import { ask, jobLog, named, POLL_MS, pull, reply } from "./gh.ts";
import { failure, next, type Pull, readable, verdict } from "./state.ts";

const HELP = `Usage: bin/pr <command> [number]        (no number: the current branch's pull request)

  status              what it still needs: failed checks, open threads, the review; how long its gate took
  wait [--minutes N]  the same, once nothing is running or something failed (default 60 minutes)
  failures            each failed leg: the end of its log, and the command that reproduces it here
  threads [--json]    the review threads to answer, whole, with their ids
  review              the developerz.ai verdict on the newest commit
  reply <thread> <text> [--resolve]
                      answer a thread; --resolve when the answer settles it

Where GitHub's limit of questions an hour is used up, it says so and waits for the next hour's.
Exit 0 when nothing is left to do, 1 when something is, 2 on usage, 3 when \`wait\` ran out of time.`;

async function status(p: Pull): Promise<number> {
  console.log(`#${p.number} ${p.url}`);
  const { lines } = next(p);
  for (const l of lines) console.log(`  ${l}`);
  // The gate's last job names its run, once it has ended.
  const gate = p.checks.find((c) => c.name === "check" && c.state !== "pending");
  const run = /\/actions\/runs\/(\d+)\//.exec(gate?.url ?? "")?.[1];
  if (run) console.log(`  ${await times(async (path) => JSON.parse(await ask("api", `repos/{owner}/{repo}/${path}`)), run)}`);
  return lines[0]?.startsWith("green") ? 0 : 1;
}

async function wait(number: string | undefined, minutes: number): Promise<number> {
  const end = Date.now() + minutes * 60_000;
  const which = await named(number);
  for (;;) {
    const p = await pull(which);
    if (next(p).done) return status(p);
    if (Date.now() > end) {
      await status(p);
      return 3;
    }
    await Bun.sleep(POLL_MS);
  }
}

async function failures(p: Pull): Promise<number> {
  // The last job only reports the others.
  const failed = p.checks.filter((c) => c.state === "fail" && c.name !== "check");
  for (const c of failed) {
    console.log(`✗ ${c.name}   here: ${gateOf(c.name)}   ${c.url}`);
    const job = /\/job\/(\d+)/.exec(c.url)?.[1];
    if (job === undefined) continue;
    for (const l of failure(await jobLog(job))) console.log(`  ${l}`);
  }
  if (failed.length === 0) console.log("no failed leg");
  return failed.length > 0 ? 1 : 0;
}

function threads(p: Pull, json: boolean): number {
  const open = p.threads.filter((t) => !t.answered);
  if (json)
    console.log(
      JSON.stringify(
        open.map((t) => ({ ...t, body: readable(t.body) })),
        null,
        1,
      ),
    );
  else
    for (const t of open)
      console.log(`${t.id}  ${t.path}:${t.line ?? "?"}  ${t.severity}  @${t.author}\n${readable(t.body).replace(/^/gm, "    ")}\n`);
  if (!json) console.log(`${open.length} open`);
  return open.length > 0 ? 1 : 0;
}

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      json: { type: "boolean", default: false },
      minutes: { type: "string", default: "60" },
      resolve: { type: "boolean", default: false },
    },
  });
  const [command, ...rest] = positionals;
  const now = async () => pull(await named(rest[0]));
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  switch (command) {
    case "status":
      return status(await now());
    case "wait":
      return wait(rest[0], Number(values.minutes));
    case "failures":
      return failures(await now());
    case "threads":
      return threads(await now(), values.json);
    case "review": {
      const r = verdict(await now());
      console.log(r ? `${r.state}\n\n${readable(r.body)}` : "no developerz.ai review of the newest commit yet");
      return r ? 0 : 1;
    }
    case "reply": {
      const [thread, ...words] = rest;
      if (thread === undefined || words.length === 0) break;
      reply(thread, words.join(" "), values.resolve);
      return 0;
    }
  }
  console.error(HELP);
  return 2;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/pr: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
