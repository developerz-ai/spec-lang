// The two runs of a law over two traces, of a program in which something waits or falls due.

import type * as rt from "../../src/runtime/index.ts";
import type { Sides } from "./pair.ts";
import { begun, TraceEngine } from "./trace.ts";
import type { World } from "./world.ts";

export function waiting<W extends World<W>, V>(kernel: rt.Kernel<W>): Sides<W, V> {
  return (r, rng, law, seed, start) => {
    const first = begun(kernel, r, rng, law, seed, start);
    const w = start.from === "given" ? start.begin() : r.fresh();
    const second = new TraceEngine(r, w, kernel, first.start);
    w.engine = second;
    w.restore(first.w.save());
    second.watches(law);
    return [first, second];
  };
}
