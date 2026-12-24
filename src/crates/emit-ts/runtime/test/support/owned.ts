// What a trace hands to a parameter `own T`: a value of the ledger of `T`, which somebody owns, never one that was made
// up. A rule that wants more of them than there are is not called.

import * as rt from "../../src/runtime/index.ts";
import type { Owners } from "./checks.ts";

/** What the ledgers of a world hold that a call has not taken yet. */
class Left {
  private readonly ledgers = new Map<string, unknown[]>();

  constructor(private readonly world: object) {}

  of(ledger: string): unknown[] {
    let left = this.ledgers.get(ledger);
    if (left === undefined) {
      left = [...((this.world as Record<string, unknown>)[ledger] as readonly unknown[])];
      this.ledgers.set(ledger, left);
    }
    return left;
  }
}

/** The places of the parameters of `rule` that take an owned value, each with its ledger. */
function wanted(rule: rt.RuleInfo<never>): (readonly [number, string])[] {
  return rule.params.flatMap((p, i) => (p.owned === undefined ? [] : [[i, p.owned] as const]));
}

export const owners: Owners = {
  callable(rules, world) {
    return rules.filter((rule) => {
      const left = new Left(world);
      return wanted(rule as unknown as rt.RuleInfo<never>).every(([, ledger]) => left.of(ledger).pop() !== undefined);
    });
  },

  draw(rule, world, rng) {
    const left = new Left(world);
    return new Map(
      wanted(rule).map(([i, ledger]) => {
        const owned = left.of(ledger);
        return [i, owned.splice(rng.below(owned.length), 1)[0]];
      }),
    );
  },

  areOwned({ rule, args }, world) {
    const left = new Left(world);
    return wanted(rule).every(([i, ledger]) => {
      const owned = left.of(ledger);
      const at = owned.findIndex((x) => rt.equal(x, args[i]));
      return at >= 0 && owned.splice(at, 1).length === 1;
    });
  },
};
