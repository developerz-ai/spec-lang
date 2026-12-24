// The draws of dates, in whole days from 1970-01-01. They lean on the dates a program mentions and holds, and never on
// its whole numbers.
#ifndef RT_DRAW_DATE_HPP
#define RT_DRAW_DATE_HPP

#include "rt/date.hpp"
#include "rt/draw.hpp"

namespace rt::test {

namespace detail {
inline Int days(Rng& rng, std::uint64_t below) {
  return Int{static_cast<std::int64_t>(rng.below(below))};
}

// The first of a month.
inline Int begins(Int year, Int month) {
  return date(static_cast<int>(year.to_long()), static_cast<int>(month.to_long()), 1).n;
}

inline Int of_these_years(Rng& rng) {
  return rng.between(date(2020, 1, 1).n, date(2031, 12, 31).n);
}

// A known date, the day before or after it, or one some days away.
inline std::optional<Int> near_date(Rng& rng, const Known<Int>& known) {
  const std::optional<Int> found = known.one(rng);
  if (!found) return std::nullopt;
  Int day = *found;
  const auto way = rng.below(8);
  if (way == 0) {
    day = day - rng.between(2_i, 400_i);
  } else if (way == 1) {
    day = day + rng.between(2_i, 400_i);
  } else if (way == 5) {
    day = day - 1_i;
  } else if (way > 5) {
    day = day + 1_i;
  }
  if (day < first_date.n || day > last_date.n) return std::nullopt;
  return day;
}
}  // namespace detail

// One near a known date, a day of these years, the end of a February, of a year or of a month, or any.
inline Date draw_date(Rng& rng, const Known<Int>& known) {
  const auto way = rng.below(16);
  if (way < 7) {
    const std::optional<Int> day = detail::near_date(rng, known);
    return {day ? *day : detail::of_these_years(rng)};
  }
  if (way < 11) return {detail::of_these_years(rng)};
  if (way < 14) {
    const Int end = detail::begins(rng.between(1890_i, 2110_i), way < 13 ? 3_i : 1_i);
    return {end - detail::days(rng, way < 13 ? 3 : 2)};
  }
  if (way == 14) {
    const Int year = rng.between(2020_i, 2031_i);
    const Int end = detail::begins(year, rng.between(1_i, 12_i));
    return {end - detail::days(rng, 2)};
  }
  return {rng.between(first_date.n, last_date.n)};
}

}  // namespace rt::test

#endif  // RT_DRAW_DATE_HPP
