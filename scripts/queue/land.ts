// Hands a worktree in and waits until it has landed. Usage: bin/land --help
import { existsSync, readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { makeRoom } from "../lib/disk.ts";
import { ROOT } from "../lib/files.ts";
import { goesFirst } from "../lib/memory.ts";
import { fullShare } from "../lib/share.ts";
import { home } from "./home.ts";
import { layOut } from "./layout.ts";
import { clock, RESERVED_MIN } from "./queue.ts";
import { take } from "./take.ts";

const HELP = `Usage: bin/land "<message>"      in a worktree that bin/take made
       bin/land -F <file>        the message from a file
       bin/land --undo ..        it means to take back what others landed, or hundreds of files away: refused without
       bin/land --status         who is being checked and where, who waits, who has a reservation, and who was sent back within the hour, why, and what is next
       bin/land --reserve        until this one has landed or was refused, for ${RESERVED_MIN} minutes at most, nobody lands
                                 what would conflict with it; everybody else goes on
       bin/land --release        gives that back
       bin/land --withdraw       takes back what this one handed in, also while it is checked; \`--withdraw <name>\` another's

Hands in the files as they are now, committed or not, its programs in their layout: go on working in it while this waits. It is merged with what others landed, the tools
mend what they can (layouts, printed code), and \`bin/check --landing\` is asked of the result, with up to seven others
that wait along. When nothing is red that was not red before, the branch of the queue takes it as one commit with this message,
and the worktree is brought up to date. Else it says what is red or which files conflict, and nothing has changed.
Once it has landed the worktree is brought up to date, when nothing is built there any more; end that wait, and bin/take does it.
It waits as long as this command runs: end that, and the landing is dropped, which \`--status\` says until you hand in again or withdraw.

Where the repository says \`git config queue.where github\` that is asked on GitHub's machines, and the files are PUBLIC from
then on: they are scanned for anything private or secret first. When GitHub gives no answer it is asked here.

What git does not ignore there is handed in: keep notes and logs under tmp/.

Reserve when a large change conflicts again because others landed while you merged: then bin/take, solve, bin/land.

Exit 0 when it has landed and the worktree is up to date, 1 when not, 2 on usage.`;

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      help: { type: "boolean", short: "h" },
      file: { type: "string", short: "F" },
      undo: { type: "boolean" },
      status: { type: "boolean" },
      reserve: { type: "boolean" },
      release: { type: "boolean" },
      withdraw: { type: "boolean" },
    },
  });
  if (values.help) {
    console.log(HELP);
    return 0;
  }
  const { queue, copy, trailer } = home(ROOT);
  if (values.status) {
    console.log(queue.status());
    return 0;
  }
  const back = values.withdraw ? (positionals[0] ?? copy) : undefined;
  if (back !== undefined) {
    console.log(await queue.withdraw(back));
    return 0;
  }
  if (copy === undefined)
    throw new Error("this folder is no worktree of bin/take: bin/take <name>, in the repository, makes one to work and land in");
  if (values.release) {
    console.log(queue.release(copy) ? "given back" : "it was not reserved for this one");
    return 0;
  }
  if (values.reserve) {
    const { name, at } = await queue.reserve(copy, ROOT);
    console.log(`reserved for ${name} since ${clock(at)}, until it has landed or was refused, for ${RESERVED_MIN} minutes at most`);
    if (name === copy) console.log(`now: ${queue.status()}\nWhen no run is left: bin/take, solve what conflicts, bin/land.`);
    return name === copy ? 0 : 1;
  }
  if (values.file && !existsSync(values.file)) throw new Error(`${values.file}: no such file`);
  const message = (values.file ? readFileSync(values.file, "utf8") : (positionals[0] ?? "")).trim();
  if (message === "" || positionals.length > (values.file ? 0 : 1)) {
    console.error(HELP);
    return 2;
  }
  goesFirst();
  await fullShare();
  process.chdir(ROOT); // the folder this was started in may go while it waits
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.on(signal, () => {
      queue.leave();
      process.exit(130);
    });
  makeRoom();
  const laid = layOut(ROOT, queue.changed(copy, ROOT));
  if (laid.length > 0) console.log(`laid out anew before it is handed in: ${laid.join(", ")}`);
  const { landed, says } = await queue.land(
    copy,
    ROOT,
    trailer && !message.includes(trailer) ? `${message}\n\n${trailer}\n` : `${message}\n`,
    values.undo,
  );
  console.log(says);
  return landed ? await take(ROOT, []) : 1;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (e) {
    const error = e as Error & { code?: string };
    console.error(`bin/land: ${error.message}`);
    process.exit(error.code?.startsWith("ERR_PARSE_ARGS") ? 2 : 1);
  }
}
