// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/time.hpp"

#include <array>

namespace rt {

Text show(Time value) {
  static constexpr std::array<std::pair<const char*, Time>, 7> units{
      {{"d", 1_d}, {"h", 1_h}, {"min", 1_min}, {"s", 1_s}, {"ms", 1_ms}, {"us", 1_us}, {"ns", 1_ns}}};
  const int128 n = value.n.value();
  if (n == 0) return "0s";
  for (const auto& [name, unit] : units) {
    const int128 size = unit.n.value();
    if (n % size == 0) return to_string(Int::wide(n / size)) + name;
  }
  return to_string(value.n) + "ns";
}

}  // namespace rt
