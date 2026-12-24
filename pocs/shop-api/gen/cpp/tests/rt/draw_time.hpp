// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The draws of lengths of time, in whole nanoseconds. They lean on the lengths of time a program mentions and holds, and
// never on its whole numbers.
#ifndef RT_DRAW_TIME_HPP
#define RT_DRAW_TIME_HPP

#include <array>

#include "rt/draw.hpp"
#include "rt/time.hpp"

namespace rt::test {

namespace detail {
// One to sixty of one unit.
inline Time few(Rng& rng) {
  static constexpr std::array<Time, 7> units = {1_ns, 1_us, 1_ms, 1_s, 1_min, 1_h, 1_d};
  const Time unit = units.at(rng.below(units.size()));
  return {unit.n * rng.between(1_i, 60_i)};
}
}  // namespace detail

// None, one near a known one, a few of one unit, before the beginning, or of any magnitude.
inline Time draw_time(Rng& rng, const Known<Int>& known) {
  const auto way = rng.below(16);
  if (way < 2) return 0_s;
  if (way < 9) {
    const std::optional<Int> n = near(rng, known);
    return n ? Time{*n} : detail::few(rng);
  }
  if (way < 14) return detail::few(rng);
  return way == 14 ? -detail::few(rng) : Time{magnitude(rng)};
}

// One of lo..=hi.
inline Time draw_time(Rng& rng, const Known<Int>& known, Time lo, Time hi) {
  return {range(rng, lo.n, hi.n, [&] { return near(rng, known); })};
}

}  // namespace rt::test

#endif  // RT_DRAW_TIME_HPP
