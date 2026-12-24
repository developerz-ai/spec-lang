// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Lengths of time and moments, in whole nanoseconds.
#ifndef RT_TIME_HPP
#define RT_TIME_HPP

#include <optional>
#include <string_view>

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
// The time of `90s`, as a literal has it.
std::optional<Time> read_time(std::string_view text);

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

#endif  // RT_TIME_HPP
