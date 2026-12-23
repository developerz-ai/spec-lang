// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Lengths of time and moments, in whole nanoseconds.
#pragma once

#include "rt/value.hpp"

namespace rt {

struct Time {
  Int n;

  friend constexpr Time operator+(Time a, Time b) {
    return {a.n + b.n};
  }
  friend constexpr Time operator-(Time a, Time b) {
    return {a.n - b.n};
  }
  friend constexpr Time operator-(Time a) {
    return {-a.n};
  }
  friend constexpr std::strong_ordering operator<=>(Time, Time) = default;
  friend constexpr bool operator==(Time, Time) = default;
};

// In the longest unit that divides it: `10min`, `-90s`, `0s`.
Text show(Time value);

inline namespace literals {
constexpr Time operator""_ns(const char* digits) {
  return {operator""_i(digits)};
}
constexpr Time operator""_us(const char* digits) {
  return {operator""_i(digits) * 1'000};
}
constexpr Time operator""_ms(const char* digits) {
  return {operator""_i(digits) * 1'000'000};
}
constexpr Time operator""_s(const char* digits) {
  return {operator""_i(digits) * 1'000'000'000};
}
constexpr Time operator""_min(const char* digits) {
  return {operator""_i(digits) * 60'000'000'000};
}
constexpr Time operator""_h(const char* digits) {
  return {operator""_i(digits) * 3'600'000'000'000};
}
constexpr Time operator""_d(const char* digits) {
  return {operator""_i(digits) * 86'400'000'000'000};
}
}  // namespace literals

}  // namespace rt
