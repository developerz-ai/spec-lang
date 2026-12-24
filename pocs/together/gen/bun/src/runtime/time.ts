// The spec-lang runtime of the TypeScript printer: `Time`, a whole number of nanoseconds, and `Date`, of days.

import type { Int } from "./int.ts";
import { WholeType, type Worded } from "./types.ts";

const UNITS: readonly (readonly [string, bigint])[] = [
  ["d", 86_400_000_000_000n],
  ["h", 3_600_000_000_000n],
  ["min", 60_000_000_000n],
  ["s", 1_000_000_000n],
  ["ms", 1_000_000n],
  ["us", 1_000n],
  ["ns", 1n],
];

export class TimeType extends WholeType implements Worded<Int> {
  readonly key = "Time";
  /** In the largest unit that divides it: `90s`. */
  show(v: Int): string {
    if (v === 0n) return "0s";
    const [unit, size] = UNITS.find(([, size]) => v % size === 0n) ?? ["ns", 1n];
    return `${v / size}${unit}`;
  }
  text(v: Int): string {
    return this.show(v);
  }
  read(word: string): Int | undefined {
    const [, count, unit] = /^(-?[0-9]+)([a-z]+)$/.exec(word) ?? [];
    const size = UNITS.find(([name]) => name === unit)?.[1];
    return count === undefined || size === undefined ? undefined : BigInt(count) * size;
  }
}

/** The days a literal can write: `0001-01-01` and `9999-12-31`. */
export const FIRST_DAY = -719_162n;
export const LAST_DAY = 2_932_896n;

/** Days since 1970-01-01, in the calendar of today at any time. */
export class DateType extends WholeType implements Worded<Int> {
  readonly key = "Date";
  year(v: Int): Int {
    return civil(v)[0];
  }
  month(v: Int): Int {
    return civil(v)[1];
  }
  day(v: Int): Int {
    return civil(v)[2];
  }
  /** 1 for Monday to 7 for Sunday: 1970-01-01 was a Thursday. */
  weekday(v: Int): Int {
    return ((((v + 3n) % 7n) + 7n) % 7n) + 1n;
  }
  /** `2026-12-23`. */
  text(v: Int): string {
    return civil(v)
      .map((n, i) => n.toString().padStart(i === 0 ? 4 : 2, "0"))
      .join("-");
  }
  /** The day of `2026-12-23`, when the calendar has it. */
  read(word: string): Int | undefined {
    if (!/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(word)) return undefined;
    // In JavaScript a year below 100 is one of 1900, so all of it is counted 400 years on, when the calendar is the same.
    const [year, month, day] = word.split("-").map(Number) as [number, number, number];
    const days = BigInt(Date.UTC(year + 400, month - 1, day) / 86_400_000) - ERA;
    return this.conform(days) === undefined && this.text(days) === word ? days : undefined;
  }
  show(v: Int): string {
    return `date"${this.text(v)}"`;
  }
  override conform(v: Int): string | undefined {
    return FIRST_DAY <= v && v <= LAST_DAY ? undefined : "the calendar has no such day";
  }
}

/** The days of 400 years, after which the calendar repeats, and from 0000-03-01 to 1970-01-01. */
const ERA = 146_097n;
const EPOCH = 719_468n;

/** Year, month, day. */
function civil(days: Int): [Int, Int, Int] {
  // A year counted from March has its leap day last.
  const day = days + EPOCH;
  const era = (day < 0n ? day - ERA + 1n : day) / ERA;
  const inEra = day - era * ERA;
  const year = (inEra - inEra / 1_460n + inEra / 36_524n - inEra / 146_096n) / 365n;
  const inYear = inEra - (365n * year + year / 4n - year / 100n);
  const month = (5n * inYear + 2n) / 153n;
  return [
    year + era * 400n + (month < 10n ? 0n : 1n),
    month < 10n ? month + 3n : month - 9n,
    inYear - (153n * month + 2n) / 5n + 1n,
  ];
}

export const time = new TimeType();
export const date = new DateType();
