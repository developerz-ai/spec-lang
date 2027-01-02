// Whether the toolchain still has what promised.json holds, and what is new since. The leg `promises` runs it.
// Usage: bun scripts/release/promised.ts [--write]
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Tree } from "../gate/inputs.ts";
import { toolchain } from "../gate/toolchain.ts";
import { asked } from "../lib/asked.ts";
import { ROOT, treeFiles } from "../lib/files.ts";
import { promises } from "./ask.ts";
import { added, broken, PROMISED, type Promises, promised, withNumbers } from "./promises.ts";
import { keysOf } from "./replies.ts";
import { version } from "./version.ts";

const HELP = `Usage: bun scripts/release/promised.ts [--write]

Asks the toolchain for what docs/STABILITY.md promises and compares it with scripts/release/promised.json. Exit 1 when something
is gone or of another kind, when no question shows a key that the sources set, or when src/README.md does not describe one.

  --write   puts what there is now into the file. Not within 1.x: there only scripts/release/bump.ts does, and nothing may be gone`;

/** What sets keys that no reply to a command has: what is kept on a disk, a session of \`mcp\`, the judge's own answers. */
const ELSEWHERE = [
  "cache/src/",
  "testing/src/codec.rs",
  "testing/src/found.rs",
  "testing/src/seen.rs",
  "verbs/src/batch.rs",
  "verbs/src/session.rs",
  "verbs/src/test/given.rs",
];

/** Keys that no question here can bring about, and what holds them instead. */
const NOT_SHOWN: Record<string, string> = {
  ...Object.fromEntries(
    ["after", "before", "reads"].map((key) => [key, "of a request that somebody writes: verbs/src/edit/tests/forms.rs"]),
  ),
  ...Object.fromEntries(
    ["here", "there"].map((key) => [key, "of a check that a language answers otherwise, which would be a mistake of its printer"]),
  ),
  ...Object.fromEntries(
    ["not", "wrong"].map((key) => [key, "of a language that does not build, or is a mistake of its printer: verbs/src/bench.rs"]),
  ),
  ...Object.fromEntries(
    ["neverReached", "over", "private", "untested"].map((key) => [key, "not promised, and in few answers: verbs/tests"]),
  ),
  ...Object.fromEntries(
    ["lost", "mayBeNew", "unread"].map((key) => [key, "of a ledger that another text or version wrote: verbs/tests/prove.rs"]),
  ),
  refused: "of a write that an `@access` may refuse: verbs/tests/prove.rs",
  number: "where a run of --watch begins: cli/tests/watch.rs",
  steps: "of a diagnostic in a session of `mcp`: verbs/tests/again.rs",
  whole: "of a diagnostic in a session of `mcp`: verbs/tests/again.rs",
};

/** How many names, options, arguments and keys there are to hold. */
const count = (of: unknown): number =>
  of !== null && typeof of === "object" ? Object.values(of).reduce((n: number, one) => n + count(one), 0) : 1;

/** The keys that the sources set in an answer and no question has shown. */
export function unshown(sources: [file: string, text: string][], shown: Set<string>): string[] {
  return sources.flatMap(([file, text]) => {
    const [own = ""] = text.split("#[cfg(test)]");
    const set = new Set([...own.matchAll(/\.set(?:_opt)?\(\s*"([A-Za-z]+)"/g)].map(([, key = ""]) => key));
    return [...set]
      .filter((key) => !shown.has(key) && NOT_SHOWN[key] === undefined)
      .map((key) => `no question shows the key ${key} of ${file}`);
  });
}

/** The keys that are promised and stand nowhere in the README's "The reply" and "Editing". */
export function undescribed(readme: string, replies: Promises["replies"]): string[] {
  const text = readme.slice(readme.indexOf("\n### The reply\n"), readme.indexOf("\n### Tools for an agent\n"));
  const words = new Set([...text.matchAll(/`([^`\n]+)`/g)].flatMap(([, code = ""]) => code.match(/[A-Za-z]+/g) ?? []));
  return Object.entries(replies).flatMap(([form, keys]) => {
    const missing = new Set(Object.keys(keys).flatMap(keysOf));
    return [...missing]
      .filter((key) => key !== "*" && !words.has(key))
      .map((key) => `src/README.md does not say what ${key} is, of ${form}`);
  });
}

const major = (of: string): string | undefined => of.split(".")[0];

/** What a version may not lose that `then` had: nothing of another major one. */
export const gone = (then: Promises, now: Promises): string[] => (major(then.version) === major(now.version) ? broken(then, now) : []);

export const write = (now: Promises): void => writeFileSync(PROMISED, `${JSON.stringify(withNumbers(promised(), now), null, 2)}\n`);

async function main(args: string[]): Promise<number> {
  const writes = args[0] === "--write";
  if (args.length > (writes ? 1 : 0)) {
    console.log(HELP);
    return args[0] === "--help" ? 0 : 2;
  }
  const { now, keys } = await promises(await toolchain(new Tree()), version());
  const then = promised();
  const lost = then === undefined ? [] : gone(then, now);
  const sources = treeFiles()
    .filter((f) => /^src\/crates\/(cli|diag|testing|verbs)\/src\/.*(?<!tests)\.rs$/.test(f) && !/\/tests\//.test(f))
    .filter((f) => !ELSEWHERE.some((of) => f.includes(of)))
    .map((f): [string, string] => [f, readFileSync(join(ROOT, f), "utf8")]);
  const wrong = [...unshown(sources, keys), ...undescribed(readFileSync(join(ROOT, "src/README.md"), "utf8"), now.replies)];
  for (const line of [...lost, ...wrong]) console.log(line);
  asked(count(now), "promises");
  if (writes) {
    if (lost.length > 0 && major(now.version) !== "0") {
      console.log(`${then?.version} promised this for all of ${major(now.version)}.x (docs/STABILITY.md): nothing is written`);
      return 1;
    }
    write(now);
    return wrong.length === 0 ? 0 : 1;
  }
  if (then === undefined) console.log("scripts/release/promised.json is not there: `bun scripts/release/promised.ts --write` makes it");
  else {
    const comes = added(then, now);
    if (comes.length > 0) console.log(`new since ${then.version}, for CHANGELOG.md:\n${comes.map((line) => `  ${line}`).join("\n")}`);
    if (lost.length > 0 && major(now.version) === "0")
      console.log("Before 1.0 this may be meant: then `bun scripts/release/promised.ts --write`");
  }
  return then === undefined || lost.length + wrong.length > 0 ? 1 : 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
