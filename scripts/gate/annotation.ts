// A red leg as GitHub shows it on the page of the run and in the diff of a pull request: what failed, where, and the command
// that repeats it. Of a step that is no leg: bun scripts/gate/annotation.ts <name> <command> <file with its log>
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const NAMED = 5;

/** `--> crates/ir/src/a.rs:3:5` of the compilers, `panicked at crates/ir/tests/a.rs:3:5` of a test, `error[E-TYPE] libs/a.slg:3:5`. */
const PLACE = /(?:^|[\s(])([\w@./-]+\.\w+):(\d+)(?::(\d+))?\b/gm;

/** The first place a log names that is in this repository: cargo says its paths from src/. */
export function placeIn(log: string, isThere = (file: string) => existsSync(join(ROOT, file))): string {
  for (const [, path = "", line, column] of log.matchAll(PLACE)) {
    const file = [path, `src/${path}`].find((f) => !f.startsWith("/") && isThere(f));
    if (file) return `file=${file},line=${line}${column ? `,col=${column}` : ""},`;
  }
  return "";
}

const inValue = (text: string): string => text.replaceAll("%", "%25").replaceAll("\r", "%0D").replaceAll("\n", "%0A");
const inTitle = (text: string): string => inValue(text).replaceAll(":", "%3A").replaceAll(",", "%2C");

export function annotation(red: { leg: { name: string }; failed: string[] }[], command: string, log: string): string {
  const failed = red.flatMap((r) => r.failed);
  const more = failed.length > NAMED ? [`and ${failed.length - NAMED} more`] : [];
  const says = [...failed.slice(0, NAMED), ...more, `again: ${command}`].join("\n");
  return `::error ${placeIn(log)}title=${inTitle(red.map((r) => r.leg.name).join(" "))} is red::${inValue(says)}`;
}

if (import.meta.main) {
  const [name = "", command = "", log = ""] = process.argv.slice(2);
  console.log(annotation([{ leg: { name }, failed: [] }], command, readFileSync(log, "utf8")));
}
