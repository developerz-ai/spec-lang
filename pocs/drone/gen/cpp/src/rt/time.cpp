// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/time.hpp"

#include <algorithm>
#include <array>
#include <utility>

namespace rt {

namespace {
constexpr std::array<std::pair<const char*, Time>, 7> units{
    {{"d", 1_d}, {"h", 1_h}, {"min", 1_min}, {"s", 1_s}, {"ms", 1_ms}, {"us", 1_us}, {"ns", 1_ns}}};
}  // namespace

Text show(Time value) {
  const int128 n = value.n.value();
  if (n == 0) return "0s";
  for (const auto& [name, unit] : units) {
    const int128 size = unit.n.value();
    if (n % size == 0) return to_string(Int::wide(n / size)) + name;
  }
  return to_string(value.n) + "ns";
}

std::optional<Time> read_time(std::string_view text) {
  const bool negative = text.starts_with('-');
  const std::string_view rest = text.substr(negative ? 1 : 0);
  const std::size_t count = std::min(rest.find_first_not_of("0123456789"), rest.size());
  const auto unit =
      std::ranges::find(units, rest.substr(count), [](const auto& u) { return std::string_view{u.first}; });
  if (count == 0 || unit == units.end()) return std::nullopt;
  int128 n = 0;
  // Downwards, where there is one number more.
  for (const char c : rest.substr(0, count)) {
    if (__builtin_mul_overflow(n, 10, &n) || __builtin_sub_overflow(n, c - '0', &n)) return std::nullopt;
  }
  if (__builtin_mul_overflow(n, unit->second.n.value(), &n)) return std::nullopt;
  if (!negative && __builtin_sub_overflow(int128{0}, n, &n)) return std::nullopt;
  return Time{Int::wide(n)};
}

}  // namespace rt
