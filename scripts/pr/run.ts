// The pull request loop: push, wait, fix what is red, answer the review, push. Usage: bin/pr --help
import { parseArgs } from "node:util";
import { gh, pull, reply } from "./gh.ts";
import { next, type Pull, readable, verdict } from "./state.ts";

const HELP = `Usage: bin/pr <command> [number]        (no number: the current branch's pull request)

  status              what it still needs: failed checks, open threads, the review
  wait [--minutes N]  the same, once nothing is running or something failed (default 60 minutes)
  failures            each failed leg: the end of its log, and the command that reproduces it here
  threads [--json]    the review threads to answer, whole, with their ids
  review              the developerz.ai verdict on the newest commit
  reply <thread> <text> [--resolve]
                      answer a thread; --resolve when the answer settles it

Exit 0 when nothing is left to do, 1 when something is, 2 on usage, 3 when \`wait\` ran out of time.`;

const LOG_TAIL = 60;

function status(p: Pull): number {
  console.log(`#${p.number} ${p.url}`);
  const { lines } = next(p);
  for (const l of lines) console.log(`  ${l}`);
  return lines[0]?.startsWith("green") ? 0 : 1;
}

async function wait(number: string | undefined, minutes: number): Promise<number> {
  const end = Date.now() + minutes * 60_000;
  for (;;) {
    const p = pull(number);
    if (next(p).done) return status(p);
    if (Date.now() > end) {
      status(p);
      return 3;
    }
    await Bun.sleep(20_000);
  }
}

function failures(p: Pull): number {
  // The last job only reports the others.
  const failed = p.checks.filter((c) => c.state === "fail" && c.name !== "check");
  for (const c of failed) {
    console.log(`✗ ${c.name}   here: bin/check ${c.name}   ${c.url}`);
    const job = /\/job\/(\d+)/.exec(c.url)?.[1];
    if (job === undefined) continue;
    // The job's own log, which exists as soon as the job ends; `gh run view` waits for the whole run.
    const log = gh("api", "--allow-escape-sequences", `repos/{owner}/{repo}/actions/jobs/${job}/logs`);
    const text = log
      .trimEnd()
      .split("\n")
      .map((l) => Bun.stripANSI(l.replace(/^\S+Z /, "")));
    const end = text.findLastIndex((l) => l.startsWith("##[error]"));
    console.log(
      text
        .slice(0, end < 0 ? undefined : end + 1)
        .slice(-LOG_TAIL)
        .map((l) => `  ${l}`)
        .join("\n"),
    );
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
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  switch (command) {
    case "status":
      return status(pull(rest[0]));
    case "wait":
      return wait(rest[0], Number(values.minutes));
    case "failures":
      return failures(pull(rest[0]));
    case "threads":
      return threads(pull(rest[0]), values.json);
    case "review": {
      const r = verdict(pull(rest[0]));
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
