// Hands a copy in and waits until it has landed. Usage: bin/land --help
import { existsSync, readFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { ROOT } from "../lib/files.ts";
import { home } from "./home.ts";
import { take } from "./take.ts";

const HELP = `Usage: bin/land "<message>"      in a copy that bin/take made
       bin/land -F <file>        the message from a file
       bin/land --status         who is being checked, and who waits

Hands in the copy as it is now: go on working in it while this waits. It is merged with what others landed, the tools
mend what they can (layouts, printed code), and \`bin/check --landing\` is asked of the result, with up to four others that
wait along. When nothing is red that was not red before, the branch of the queue takes it as one commit with this message,
and the copy is brought up to date. Else it says what is red or which files conflict, and nothing has changed.

What git does not ignore in the copy is handed in: keep notes and logs under tmp/.

Exit 0 when it has landed and the copy is up to date, 1 when not, 2 on usage.`;

async function main(): Promise<number> {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { help: { type: "boolean", short: "h" }, file: { type: "string", short: "F" }, status: { type: "boolean" } },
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
  if (values.file && !existsSync(values.file)) throw new Error(`${values.file}: no such file`);
  const message = (values.file ? readFileSync(values.file, "utf8") : (positionals[0] ?? "")).trim();
  if (message === "" || positionals.length > (values.file ? 0 : 1)) {
    console.error(HELP);
    return 2;
  }
  if (copy === undefined) throw new Error("this is the repository itself; bin/take <name> makes a copy to work and land in");
  const { landed, says } = await queue.land(
    copy,
    ROOT,
    trailer && !message.includes(trailer) ? `${message}\n\n${trailer}\n` : `${message}\n`,
  );
  console.log(says);
  return landed ? take(ROOT, []) : 1;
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
