// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Whole numbers of 256 bits: what stands between two numbers of 128 bits and an exact answer that fits again.
#ifndef RT_WIDE_HPP
#define RT_WIDE_HPP

#include <compare>
#include <optional>
#include <utility>

#include "rt/int.hpp"

namespace rt::detail {

// `high * 2^128 + low`, ordered by value.
struct Wide {
  uint128 high = 0;
  uint128 low = 0;

  static Wide product(uint128 a, uint128 b);
  // The quotient by `d` and what is left.
  std::pair<Wide, uint128> over(uint128 d) const;
  // The number, when 128 bits hold it.
  std::optional<uint128> narrow() const {
    return high == 0 ? std::optional{low} : std::nullopt;
  }

  // The sum of two products of numbers below 2^127 has room.
  friend constexpr Wide operator+(Wide a, Wide b) {
    const uint128 low = a.low + b.low;
    return {a.high + b.high + (low < a.low ? 1 : 0), low};
  }
  // `b` is not above `a`.
  friend constexpr Wide operator-(Wide a, Wide b) {
    return {a.high - b.high - (a.low < b.low ? 1 : 0), a.low - b.low};
  }
  friend constexpr std::strong_ordering operator<=>(const Wide&, const Wide&) = default;
  friend constexpr bool operator==(const Wide&, const Wide&) = default;
};

}  // namespace rt::detail

#endif  // RT_WIDE_HPP
