// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// A number with a unit: `Quantity<Decimal<2>, "USD">`, `Quantity<Float, "m/s^2">`. The unit is a part of the type, so
// only quantities of one unit add up, and a value is no larger than its number.
#ifndef RT_QUANTITY_HPP
#define RT_QUANTITY_HPP

#include <algorithm>
#include <cstddef>
#include <string_view>
#include <utility>

#include "rt/value.hpp"

namespace rt {

// A unit as a template argument: its text, as source writes it between the brackets.
template <std::size_t N>
struct UnitText {
  char text[N] = {};
  consteval UnitText(const char (&written)[N]) {  // NOLINT: the literal is the unit
    std::copy_n(written, N, text);
  }
};

template <class Number, UnitText U>
struct Quantity {
  Number number;

  friend constexpr Quantity operator+(const Quantity& a, const Quantity& b) {
    return {a.number + b.number};
  }
  friend constexpr Quantity operator-(const Quantity& a, const Quantity& b) {
    return {a.number - b.number};
  }
  friend constexpr Quantity operator-(const Quantity& a) {
    return {-a.number};
  }
  friend constexpr std::strong_ordering operator<=>(const Quantity&, const Quantity&) = default;
  friend constexpr bool operator==(const Quantity&, const Quantity&) = default;
};

// `quantity<"USD">(19.90_dec)`.
template <UnitText U, class Number>
constexpr Quantity<Number, U> quantity(Number number) {
  return {std::move(number)};
}

namespace detail {
Text with_unit(Text number, std::string_view unit);
}

// One currency stands behind the number, `19.90USD`; any other unit, and the unit of a fraction, in brackets:
// `9.81[m/s^2]`, `1/3[USD]`.
template <class Number, UnitText U>
Text show(const Quantity<Number, U>& value) {
  return detail::with_unit(show(value.number), U.text);
}

}  // namespace rt

#endif  // RT_QUANTITY_HPP
