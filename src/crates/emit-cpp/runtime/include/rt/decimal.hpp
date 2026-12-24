// Decimals of a fixed scale, kept as the number of their last unit: `19.90` is `Decimal<2>{1990_i}`.
#ifndef RT_DECIMAL_HPP
#define RT_DECIMAL_HPP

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

}  // namespace rt

#endif  // RT_DECIMAL_HPP
