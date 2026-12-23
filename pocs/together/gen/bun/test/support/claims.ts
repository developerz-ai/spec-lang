// A law without a trace: a property that is one claim, asked in the initial world with drawn values.

import type * as rt from "../../src/runtime/index.ts";
import type { Runner } from "./checks.ts";
import { record } from "./digest.ts";
import { CheckFailed } from "./ends.ts";

/** The law in its run number `run`: throws what it stops with, or that it is false. */
export function judgeClaim<W extends rt.Machine, V>(r: Runner<W, V>, law: rt.LawInfo<W>, run: number): void {
  const args = r.drawn(law.id, law.params, run);
  law.params.forEach((p, i) => {
    record(() => `${p.name} = ${p.type.show(args[i])}`);
  });
  if (!law.body(r.fresh(), args)) throw new CheckFailed(`${law.id} is false in run ${run}`);
}
