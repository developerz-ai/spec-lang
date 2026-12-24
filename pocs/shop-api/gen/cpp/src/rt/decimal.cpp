// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/decimal.hpp"

#include <algorithm>

namespace rt::detail {

namespace {
// So many always have room.
constexpr std::size_t kMostDigits = 38;
}  // namespace

Text decimal(Int n, int scale) {
  Text digits = to_string(n);
  const Text sign = n < Int{0} ? "-" : "";
  digits.erase(0, sign.size());
  const auto after = static_cast<std::size_t>(scale);
  if (digits.size() <= after) digits.insert(0, after + 1 - digits.size(), '0');
  if (after > 0) digits.insert(digits.size() - after, ".");
  return sign + digits;
}

std::optional<Int> read_decimal(std::string_view text, int scale) {
  const auto is_number = [](std::string_view digits) {
    return !digits.empty() && std::ranges::all_of(digits, [](char c) { return c >= '0' && c <= '9'; });
  };
  const std::size_t point = text.find('.');
  const std::string_view whole = text.substr(0, point);
  const std::string_view part = point == std::string_view::npos ? std::string_view{} : text.substr(point + 1);
  const std::string_view digits = whole.starts_with('-') ? whole.substr(1) : whole;
  const auto places = static_cast<std::size_t>(scale);
  if (!is_number(digits) || (digits.size() > 1 && digits.front() == '0')) return std::nullopt;
  if ((point != std::string_view::npos && !is_number(part)) || part.size() > places) return std::nullopt;
  if (digits.size() + places > kMostDigits) return std::nullopt;
  Int number{0};
  for (const char c : Text{digits} + Text{part} + Text(places - part.size(), '0'))
    number = number * Int{10} + Int{c - '0'};
  return whole.starts_with('-') ? -number : number;
}

}  // namespace rt::detail
