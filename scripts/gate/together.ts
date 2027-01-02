// What the gate runs as one: a leg, or the tests of several. One run of nextest fills every core up to its last test,
// where one run after another waits for the longest test of each and builds in between.
import { failures } from "./again.ts";
import { shardOf, wholeOf } from "./inputs.ts";
import { type Leg, nextest, type Tests } from "./legs.ts";
import { counted, keptOf } from "./numbers.ts";

export type Item = { name: string; legs: Leg[]; run: string[] };

const filter = ({ crates, only, but }: Tests): string => {
  const all = `(${crates.map((c) => `package(spec-lang-${c})`).join(" | ")})`;
  const which = only ? `binary(${only})` : but && `not binary(${but})`;
  return which ? `(${all} & ${which})` : all;
};

/** Whether it is written down how much a leg asks. */
const isCounted = (leg: Leg): boolean => Object.keys(keptOf(leg.name)).length > 0;

/**
 * A part of a leg is alone, for its machine has nothing else to do. So is a leg that nobody has written down yet how much it
 * asks: from a log of several nobody could.
 */
export function together(due: Leg[], hasNumbers = isCounted): Item[] {
  const of = due.flatMap((l) => (l.tests && shardOf(l) === undefined && hasNumbers(l) ? [{ leg: l, tests: l.tests }] : []));
  const alone = (legs: Leg[]): Item[] => legs.map((l) => ({ name: l.name, legs: [l], run: l.run }));
  if (of.length < 2) return alone(due);
  const crates = [...new Set(of.flatMap(({ tests }) => tests.crates))];
  const run = nextest(crates, ` -E '${of.map(({ tests }) => filter(tests)).join(" | ")}'`);
  const legs = of.map(({ leg }) => leg);
  return [{ name: "rust-tests", legs, run: [run] }, ...alone(due.filter((l) => !legs.includes(l)))];
}

/**
 * The order in which the first error is known soonest: the shortest first, those that wait for a compiler after the others.
 * Where more than one runs at a time the longest starts at once beside them, or it would be all that is left at the end.
 */
export function soonest(items: Item[], atOnce: number, last: (leg: Leg) => number | undefined): Item[] {
  const cost = ({ legs }: Item) => legs.reduce((sum, l) => sum + (last(l) ?? l.seconds * 1000), 0);
  const waits = ({ legs }: Item) => Number(legs.some((l) => l.tools.includes("compiler")));
  const order = items.toSorted((a, b) => waits(a) - waits(b) || cost(a) - cost(b));
  if (atOnce === 1 || order.length === 0) return order;
  const longest = order.reduce((most, item) => (cost(item) > cost(most) ? item : most));
  return [longest, ...order.filter((item) => item !== longest)];
}

/** `verbs::edges a_test`: whether that is one of the tests. */
function has({ crates, only, but }: Tests, name: string): boolean {
  const [crate, program] = (name.split(" ")[0] as string).split("::");
  return crates.includes(crate as string) && (only === undefined || program === only) && (but === undefined || program !== but);
}

/** Whether a run of tests came to its end and says how many there were. */
export const hasEnded = (log: string): boolean => /^\s*Summary \[/m.test(log);

/**
 * Which legs of an item are red, by its log, and what failed in each. A run of tests that did not come to its end, or
 * failed without the name of a test, says nothing for any of them; nor does one that asked less than there was for those in
 * which nothing failed: the tests that are missing may be theirs.
 */
export function redOf({ legs }: Item, log: string): { leg: Leg; failed: string[] }[] {
  const names = failures(log);
  if (legs.length === 1) return legs.map((leg) => ({ leg, failed: names }));
  const red = legs.flatMap((leg) => {
    const failed = names.filter((name) => leg.tests && has(leg.tests, name));
    return failed.length > 0 ? [{ leg, failed }] : [];
  });
  if (red.length === 0 || !hasEnded(log)) return legs.map((leg) => ({ leg, failed: [] }));
  const isShort = counted(legs.map(wholeOf), log).wrong !== undefined;
  return isShort ? legs.map((leg) => red.find((r) => r.leg === leg) ?? { leg, failed: [] }) : red;
}
