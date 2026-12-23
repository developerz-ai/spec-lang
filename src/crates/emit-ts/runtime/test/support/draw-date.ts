// Draws of dates, in days from 1970-01-01.

import * as rt from "../../src/runtime/index.ts";
import type { Digits, Drawing } from "./seen.ts";

export const dates: Drawing<"dates"> = {
  kind: "dates",
  draws: (type) => type instanceof rt.DateType,
  number: (_, v) => v as bigint,
  fresh: (_, draw) => date(draw),
};

/** One near a known date, a day of these years, the end of a February, of a year or of a month, or any. */
function date(draw: Digits): bigint {
  const { rng } = draw;
  const way = rng.below(16);
  if (way < 7) return near(draw) ?? ofTheseYears(draw);
  if (way < 11) return ofTheseYears(draw);
  if (way < 13) return begins(rng.between(1890n, 2110n), 3n) - BigInt(rng.below(3));
  if (way === 13) return begins(rng.between(1890n, 2110n), 1n) - BigInt(rng.below(2));
  if (way === 14) {
    const year = rng.between(2020n, 2031n);
    return begins(year, rng.between(1n, 12n)) - BigInt(rng.below(2));
  }
  return rng.between(rt.FIRST_DAY, rt.LAST_DAY);
}

function ofTheseYears({ rng }: Digits): bigint {
  return rng.between(begins(2020n, 1n), begins(2032n, 1n) - 1n);
}

/** A known date, the day before or after it, or one some days away. */
function near(draw: Digits): bigint | undefined {
  const known = draw.known("dates");
  if (known === undefined) return undefined;
  const way = draw.rng.below(8);
  let day = known;
  if (way === 0) day -= draw.rng.between(2n, 400n);
  else if (way === 1) day += draw.rng.between(2n, 400n);
  else if (way === 5) day -= 1n;
  else if (way > 5) day += 1n;
  return rt.FIRST_DAY <= day && day <= rt.LAST_DAY ? day : undefined;
}

/** The first of a month. */
function begins(year: bigint, month: bigint): bigint {
  return BigInt(Date.UTC(Number(year), Number(month) - 1)) / 86_400_000n;
}
