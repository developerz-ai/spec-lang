// The legs in two: `built` are those that only a built toolchain mends, which takes minutes, and `now` all others. The queue
// leaves the first kind alone until GitHub calls one of them red. Usage: bun scripts/gate/mends.ts    prints both, as JSON
import { WITHOUT_EMPTY_REFUSED } from "../corpus/refused.ts";
import { LEGS, type Leg } from "./legs.ts";

export type Mends = { now: string[]; built: string[] };

const isBuilt = ({ fix = [], tools }: Leg): boolean =>
  tools.includes("compiler") && fix.some((command) => command !== WITHOUT_EMPTY_REFUSED);

export function mends(legs: Leg[]): Mends {
  const [built, now] = [legs.filter(isBuilt), legs.filter((l) => !isBuilt(l))];
  return { now: now.map((l) => l.name), built: built.map((l) => l.name) };
}

if (import.meta.main) console.log(JSON.stringify(mends(LEGS)));
