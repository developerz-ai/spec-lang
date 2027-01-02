// The legs in two: `built` are those that only a built toolchain mends, which takes minutes, and `now` all others. The queue
// leaves the first kind alone until GitHub calls one of them red. And those that build nothing, which it does here while
// machines are short. Usage: bun scripts/gate/mends.ts    prints them, as JSON
import { WITHOUT_EMPTY_REFUSED } from "../corpus/refused.ts";
import { LEGS, type Leg } from "./legs.ts";

/** `seconds`: what each takes on a runner of CI. */
export type Mends = { now: string[]; built: string[]; bare: string[]; seconds: Record<string, number> };

const isBuilt = ({ fix = [], tools }: Leg): boolean =>
  tools.includes("compiler") && fix.some((command) => command !== WITHOUT_EMPTY_REFUSED);

export function mends(legs: Leg[]): Mends {
  const [built, now] = [legs.filter(isBuilt), legs.filter((l) => !isBuilt(l))];
  return {
    now: now.map((l) => l.name),
    built: built.map((l) => l.name),
    bare: legs.filter((l) => l.tools.length === 0).map((l) => l.name),
    seconds: Object.fromEntries(legs.map((l) => [l.name, l.seconds])),
  };
}

if (import.meta.main) console.log(JSON.stringify(mends(LEGS)));
