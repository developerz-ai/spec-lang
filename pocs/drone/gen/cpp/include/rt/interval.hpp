// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `lo..=hi` or `lo..<hi` over an ordered type that is no Int: `40ms..=60ms`.
#ifndef RT_INTERVAL_HPP
#define RT_INTERVAL_HPP

#include "rt/value.hpp"

namespace rt {

template <class T>
struct Interval {
  T lo;
  T hi;
  bool inclusive = true;
  constexpr bool has(const T& x) const {
    return lo <= x && (inclusive ? x <= hi : x < hi);
  }
  friend constexpr std::strong_ordering operator<=>(const Interval&, const Interval&) = default;
  friend constexpr bool operator==(const Interval&, const Interval&) = default;
};

template <class T>
Text show(const Interval<T>& value) {
  return str(value.lo) + (value.inclusive ? "..=" : "..<") + str(value.hi);
}

}  // namespace rt

#endif  // RT_INTERVAL_HPP
