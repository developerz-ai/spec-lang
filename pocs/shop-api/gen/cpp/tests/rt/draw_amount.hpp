// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The draws of decimals and money. They lean on the numbers a program mentions and on the amounts it holds, whatever
// their digits and their currency.
#ifndef RT_DRAW_AMOUNT_HPP
#define RT_DRAW_AMOUNT_HPP

#include <array>

#include "rt/draw.hpp"
#include "rt/exact.hpp"

namespace rt::test {

namespace detail {

// A known amount, one a `step` beside it, a multiple, or how far it is from another; none past 128 bits.
inline std::optional<Exact> near(Rng& rng, const Known<Exact>& known, const Exact& step) {
  const std::optional<Exact> x = known.one(rng);
  if (!x) return std::nullopt;
  const auto way = rng.below(8);
  const Exact other = way == 0 ? known.one(rng).value_or(Exact{}) : way == 1 ? Exact::of(rng.between(2_i, 50_i)) : step;
  try {
    if (way == 1) return *x * other;
    if (way == 0 || way == 5) return *x - other;
    return way < 5 ? *x : *x + other;
  } catch (const Stop&) {
    return std::nullopt;
  }
}

// The same, cut to its digits, downwards: in units of the last one.
inline std::optional<Int> near(Rng& rng, const Known<Exact>& known, int digits) {
  try {
    const std::optional<Exact> x = near(rng, known, Exact::of(1_i, digits));
    return x ? std::optional{round(*x, digits, Rounding::floor)} : std::nullopt;
  } catch (const Stop&) {
    return std::nullopt;
  }
}

// One to a hundred of the last digit, or of a whole.
inline Int few(Rng& rng, int digits) {
  const Int n = rng.between(1_i, 100_i);
  return rng.chance(1, 2) ? n * pow(10_i, Int{std::min(digits, 30)}) : n;
}

// 1, 10, 100 or 1000.
inline Exact tens(Rng& rng) {
  return Exact::of(std::array<Int, 4>{1_i, 10_i, 100_i, 1000_i}.at(rng.below(4)));
}

// One to a hundred, with up to three digits after the point.
inline Exact few_parts(Rng& rng) {
  const Exact n = Exact::of(rng.between(1_i, 100_i));
  return n / tens(rng);
}

}  // namespace detail

// A decimal in units of its last digit: none, one near a known one, a few of the last digit or of a whole, negative, or
// of any magnitude.
inline Int draw_units(Rng& rng, const Known<Exact>& known, int digits) {
  const auto way = rng.below(16);
  if (way < 2) return 0_i;
  if (way < 9) {
    const std::optional<Int> n = detail::near(rng, known, digits);
    return n ? *n : detail::few(rng, digits);
  }
  if (way < 13) return detail::few(rng, digits);
  return way == 13 ? -detail::few(rng, digits) : magnitude(rng);
}

// One of lo..=hi, in units of its last digit.
inline Int draw_units(Rng& rng, const Known<Exact>& known, int digits, Int lo, Int hi) {
  return range(rng, lo, hi, [&] { return detail::near(rng, known, digits); });
}

// A decimal nobody has rounded.
inline Exact draw_exact(Rng& rng, const Known<Exact>& known) {
  const auto way = rng.below(16);
  if (way < 2) return {};
  if (way < 9) {
    const std::optional<Exact> x = detail::near(rng, known, Exact::of(1_i, 2));
    return x ? *x : detail::few_parts(rng);
  }
  if (way < 12) return detail::few_parts(rng);
  if (way == 12) return -detail::few_parts(rng);
  if (way < 15) {
    const Exact n = Exact::of(rng.between(-20_i, 20_i));
    return n / Exact::of(rng.between(1_i, 12_i));
  }
  const Exact n = Exact::of(magnitude(rng));
  return n / detail::tens(rng);
}

}  // namespace rt::test

#endif  // RT_DRAW_AMOUNT_HPP
