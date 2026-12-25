// Which addresses not everybody reaches stands in libs/http/contract.slg, for the host as it is written, and once more in each
// runtime, for the address that a name has. They are the same.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const HTTP = join(ROOT, "libs/http");
const RUNTIMES: Record<string, string> = {
  rust: "real/rust/calls/address.rs",
  ts: "real/ts/calls/address.ts",
  ruby: "real/ruby/lib/libs/http/calls/address.rb",
  cpp: "real/cpp/calls/address.cpp",
};

/** Every network that a text names, in its order there: `10.0.0.0/8`. */
const networks = (text: string): string[] => text.match(/(?<![\w.:/])[0-9a-f]+[.:][0-9a-f.:]*\/[0-9]+/g) ?? [];

/** What of the tables is not the same, by language. */
export function apart(): string[] {
  const contract = readFileSync(join(HTTP, "contract.slg"), "utf8");
  const table = (name: string) => networks(new RegExp(`^const ${name}: List\\[Net\\] = \\[([^\\]]*)\\]`, "m").exec(contract)?.[1] ?? "");
  const said = ["KEPT_4", "GIVEN_6", "KEPT_6"].map(table);
  const empty = said.some((nets) => nets.length === 0) ? ["libs/http/contract.slg: a table of networks is not found"] : [];
  const wrong = Object.entries(RUNTIMES).flatMap(([language, file]) => {
    // A comment may name one too.
    const lines = readFileSync(join(HTTP, file), "utf8").split("\n");
    const has = networks(lines.filter((line) => !/^\s*(\/\/|#|\*)/.test(line)).join("\n"));
    const own = new Set(has);
    const all = said.flat();
    const missing = all.filter((net) => !own.has(net));
    const more = has.filter((net) => !all.includes(net));
    return missing.length + more.length > 0
      ? [`${language}: libs/http/${file} lacks [${missing}] and has [${more}] beside contract.slg`]
      : [];
  });
  return [...empty, ...wrong];
}
