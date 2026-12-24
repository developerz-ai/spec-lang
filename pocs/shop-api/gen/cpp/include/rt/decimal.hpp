// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Decimals of a fixed scale, kept as the number of their last unit: `19.90` is `Decimal<2>{1990_i}`.
#ifndef RT_DECIMAL_HPP
#define RT_DECIMAL_HPP

#include <optional>
#include <string_view>

#include "rt/value.hpp"

namespace rt {

// `Scale` digits after the point.
template <int Scale>
struct Decimal {
  Int n;

  friend constexpr Decimal operator+(Decimal a, Decimal b) {
    return {a.n + b.n};
  }
  friend constexpr Decimal operator-(Decimal a, Decimal b) {
    return {a.n - b.n};
  }
  friend constexpr Decimal operator-(Decimal a) {
    return {-a.n};
  }
  friend constexpr std::strong_ordering operator<=>(Decimal, Decimal) = default;
  friend constexpr bool operator==(Decimal, Decimal) = default;
};

namespace detail {
Text decimal(Int n, int scale);
std::optional<Int> read_decimal(std::string_view text, int scale);

// How many of the characters stand after the point.
consteval int scale_of(std::string_view digits) {
  const std::size_t point = digits.find('.');
  return point == std::string_view::npos ? 0 : static_cast<int>(digits.size() - point - 1);
}
}  // namespace detail

inline namespace literals {
// `19.90_dec`: the digits written after the point are the scale of the type.
template <char... Digits>
constexpr auto operator""_dec() {
  constexpr char digits[] = {Digits..., '\0'};
  return Decimal<detail::scale_of(digits)>{operator""_i(digits)};
}
}  // namespace literals

// All its digits: `19.90`, `-0.05`.
template <int Scale>
Text show(Decimal<Scale> value) {
  return detail::decimal(value.n, Scale);
}

// `19.9` and `20` are what `19.90` and `20.00` are; a digit that has no place is none.
template <int Scale>
std::optional<Decimal<Scale>> read_decimal(std::string_view text) {
  const auto number = detail::read_decimal(text, Scale);
  return number ? std::optional{Decimal<Scale>{*number}} : std::nullopt;
}

// The number of `19.99USD`, whose currency stands right behind it.
template <int Scale>
std::optional<Decimal<Scale>> read_amount(std::string_view text, std::string_view currency) {
  if (!text.ends_with(currency)) return std::nullopt;
  return read_decimal<Scale>(text.substr(0, text.size() - currency.size()));
}

}  // namespace rt

#endif  // RT_DECIMAL_HPP
