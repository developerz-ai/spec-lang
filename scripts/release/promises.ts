// What programs that match on the toolchain's answers go by, and a release promises for its major version (docs/STABILITY.md): the
// codes of the diagnostics, the tools a model is served and their arguments. bump.ts keeps what a release had in promised.json, and
// a test asks that none of it is gone.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

type Tool = { arguments: string[]; required: string[] };
export type Promises = { version: string; codes: string[]; tools: Record<string, Tool> };

export const PROMISED = join(import.meta.dir, "promised.json");

/** What the sources have now. */
export function promises(version: string): Promises {
  const codes = readFileSync(join(ROOT, "src/crates/diag/codes.md"), "utf8").matchAll(/^\| `([EFW](?:-[A-Z]+)+)` \|/gm);
  type Raw = { name: string; inputSchema: { properties?: object; required?: string[] } };
  const tools = JSON.parse(readFileSync(join(ROOT, "src/crates/mcp/src/tools.json"), "utf8")) as Raw[];
  return {
    version,
    codes: [...codes].map(([, code = ""]) => code).sort(),
    tools: Object.fromEntries(
      tools.map(({ name, inputSchema: { properties = {}, required = [] } }) => [
        name,
        { arguments: Object.keys(properties).sort(), required },
      ]),
    ),
  };
}

/** What the last release had; none before the first. */
export const promised = (): Promises | undefined =>
  existsSync(PROMISED) ? (JSON.parse(readFileSync(PROMISED, "utf8")) as Promises) : undefined;

/** What would break somebody who goes by `then`, a line each. */
export function broken(then: Promises, now: Promises): string[] {
  const gone = then.codes.filter((code) => !now.codes.includes(code)).map((code) => `the code ${code} is gone`);
  const tools = Object.entries(then.tools).flatMap(([name, was]) => {
    const is = now.tools[name];
    if (is === undefined) return [`the tool ${name} is gone`];
    return [
      ...was.arguments.filter((a) => !is.arguments.includes(a)).map((a) => `the tool ${name} takes no ${a} any more`),
      ...is.required.filter((a) => !was.required.includes(a)).map((a) => `the tool ${name} asks for ${a} now`),
    ];
  });
  return [...gone, ...tools];
}
