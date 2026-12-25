// The proofs of concept: every folder of pocs/ is one, and its poc.json says what the gate and the runners must know:
//   {"tools": ["rust", "ruby", "cpp"], "programs": {"rust": "gen/rust/target/release/<bin>", ...}}
// `tools` is what its gate needs installed (scripts/gate/legs.ts names them); `programs` is each backend's built program,
// from the folder of the POC, for bin/<name> and for the parity run. One that has assets/bin/check has assets, one with
// a libs/<name>/real/ has runtimes of its own, written by hand against those of libs/, and one with a mistakes/table.json has
// mistakes to plant, which its checks have to see (scripts/poc/planted.ts).
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { ROOT } from "./files.ts";

export type Poc = {
  name: string;
  tools: string[];
  programs: Record<string, string>;
  assets: boolean;
  runtimes: boolean;
  mistakes: boolean;
};

/** The proof of concept in `dir`. */
export function readPoc(dir: string): Poc {
  const file = join(dir, "poc.json");
  const { tools, programs = {}, ...rest } = JSON.parse(readFileSync(file, "utf8")) as Record<string, unknown>;
  const text = (v: unknown): v is string => typeof v === "string" && v !== "";
  if (!Array.isArray(tools) || !tools.every(text)) throw new Error(`${file}: "tools" is a list of names`);
  if (typeof programs !== "object" || programs === null || !Object.values(programs).every(text))
    throw new Error(`${file}: "programs" gives each backend the path of its program`);
  if (Object.keys(rest).length > 0) throw new Error(`${file}: it holds "tools" and "programs", not ${Object.keys(rest).join(", ")}`);
  return {
    name: basename(dir),
    tools,
    programs: programs as Record<string, string>,
    assets: existsSync(join(dir, "assets/bin/check")),
    runtimes: [...new Bun.Glob("libs/*/real/*").scanSync({ cwd: dir, onlyFiles: false })].length > 0,
    mistakes: existsSync(join(dir, "mistakes/table.json")),
  };
}

/** Every proof of concept, by name. What a folder without a poc.json is, the gate's test asks (scripts/gate/gate.test.ts). */
export function pocs(root = join(ROOT, "pocs")): Poc[] {
  return readdirSync(root)
    .sort()
    .map((name) => join(root, name))
    .filter((dir) => existsSync(join(dir, "poc.json")))
    .map(readPoc);
}
