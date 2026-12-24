// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The draws of floats. They lean on the numbers a program mentions and on the finite floats it holds, whatever their
// unit.
#ifndef RT_DRAW_FLOAT_HPP
#define RT_DRAW_FLOAT_HPP

#include <array>
#include <cmath>
#include <limits>

#include "rt/draw.hpp"
#include "rt/float.hpp"

namespace rt::test {

namespace detail {

inline double real(Int n) {
  return static_cast<double>(n.to_long());
}
inline double below(double x) {
  return std::nextafter(x, -std::numeric_limits<double>::infinity());
}
inline double above(double x) {
  return std::nextafter(x, std::numeric_limits<double>::infinity());
}

// A known one, the next float on either side, one more, a multiple, or how far it is from another.
inline std::optional<double> near(Rng& rng, const Known<Float>& known) {
  const std::optional<Float> found = known.one(rng);
  if (!found) return std::nullopt;
  const double x = found->value();
  const auto way = rng.below(8);
  if (way == 0) return x - known.one(rng).value_or(Float{}).value();
  if (way == 1) return x * real(rng.between(2_i, 50_i));
  if (way < 5) return x;
  if (way == 5) return below(x);
  return way == 6 ? above(x) : x + 1.0;
}

// Up to a thousand, with up to three digits after the point.
inline double part(Rng& rng) {
  const double n = real(rng.between(-1000_i, 1000_i));
  return n / std::array<double, 4>{1, 10, 100, 1000}.at(rng.below(4));
}

// One of 1001 from `lo` to `hi`.
inline double inside(Rng& rng, double lo, double hi) {
  const double share = real(rng.between(0_i, 1000_i)) / 1000.0;
  return std::fmin(lo + (hi - lo) * share, hi);
}

}  // namespace detail

// Nothing is near what is not finite.
inline void see(std::vector<Float>& floats, Float x) {
  if (std::isfinite(x.value())) floats.push_back(x);
}

// Zero, one with rules of its own, a small whole one, one near a known one, one with a few digits, one halved a few
// times, or one of any magnitude.
inline Float draw_float(Rng& rng, const Known<Float>& known) {
  using Limits = std::numeric_limits<double>;
  // The last is the first whole number whose neighbour is none.
  static constexpr std::array<double, 6> odd = {Limits::quiet_NaN(),  Limits::infinity(), -Limits::infinity(),
                                                Limits::denorm_min(), Limits::max(),      9007199254740992.0};
  const auto way = rng.below(16);
  if (way == 0) return Float{0.0};
  if (way == 1) return Float{odd.at(rng.below(odd.size()))};
  if (way < 4) return Float{detail::real(rng.between(-10_i, 10_i))};
  if (way < 9) {
    const std::optional<double> x = detail::near(rng, known);
    return Float{x ? *x : detail::part(rng)};
  }
  if (way < 13) return Float{detail::part(rng)};
  if (way == 13) {
    const double n = detail::real(rng.between(-1000_i, 1000_i));
    return Float{std::ldexp(n, -static_cast<int>(rng.below(11)))};
  }
  const double digits = detail::real(rng.between(4503599627370496_i, 9007199254740991_i));
  const double size = std::ldexp(digits, static_cast<int>(rng.between(-80_i, 20_i).to_long()));
  return Float{rng.chance(1, 2) ? -size : size};
}

// One of lo..=hi: an end, one beside an end, one near a known one, or one inside.
inline Float draw_float(Rng& rng, const Known<Float>& known, Float lo, Float hi) {
  const double low = lo.value();
  const double high = hi.value();
  const auto way = rng.below(16);
  std::optional<double> x;
  if (way < 3) {
    x = std::array<double, 4>{low, high, detail::above(low), detail::below(high)}.at(rng.below(4));
  } else if (way < 7) {
    x = detail::near(rng, known);
  } else {
    x = detail::inside(rng, low, high);
  }
  return Float{x && low <= *x && *x <= high ? *x : detail::inside(rng, low, high)};
}

}  // namespace rt::test

#endif  // RT_DRAW_FLOAT_HPP
