// What `bin/test` does: every check of the program, or one shard of them, in order, one JSON line each.

import type * as rt from "../../src/runtime/index.ts";
import { type Check, type Config, DEFAULTS, type Program, Runner } from "./checks.ts";
import { Digest, recording } from "./digest.ts";

const USAGE =
  "usage: bin/test [--shard i/n] [--seed n] [--runs n] [--traces n] [--steps n] [--prefix n], with 0 <= i < n";

/** Check `k`, counted from 0, belongs to shard `index` when `k % count === index`. */
export interface Shard {
  readonly index: number;
  readonly count: number;
}

export interface Options {
  readonly shard: Shard;
  readonly config: Config;
}

/** What the arguments ask for, or undefined when they are not a use of `bin/test`. */
export function optionsOf(args: readonly string[]): Options | undefined {
  let shard: Shard = { index: 0, count: 1 };
  let config = DEFAULTS;
  for (let i = 0; i < args.length; i += 2) {
    const option = args[i]?.replace(/^--/, "") ?? "";
    const value = args[i + 1] ?? "";
    if (args[i] === "--shard") {
      const [, index, count] = /^(\d+)\/(\d+)$/.exec(value) ?? [];
      shard = { index: Number(index), count: Number(count) };
      if (!(shard.index < shard.count)) return undefined;
    } else if (args[i]?.startsWith("--") && Object.hasOwn(DEFAULTS, option) && /^\d+$/.test(value)) {
      config = { ...config, [option]: option === "seed" ? BigInt(value) : Number(value) };
    } else {
      return undefined;
    }
  }
  return { shard, config };
}

/** Runs the checks the arguments ask for and gives the exit code: 1 when one is not green, 2 on usage. */
export function main<W extends rt.Machine, V>(
  program: Program<W, V>,
  checks: readonly Check<W, V>[],
  args: readonly string[],
): number {
  const options = optionsOf(args);
  if (options === undefined) {
    console.error(USAGE);
    return 2;
  }
  const { shard, config } = options;
  const runner = new Runner(program, config);
  let red = false;
  checks.forEach((c, k) => {
    if (k % shard.count !== shard.index) return;
    const digest = new Digest();
    const { status, green, why } = recording(digest, () => runner.verdict(c));
    red ||= !green;
    const line = { check: c.name, status, ...(status === "pass" ? { digest: digest.hex() } : { why }) };
    process.stdout.write(`${JSON.stringify(line)}\n`);
  });
  return red ? 1 : 0;
}
