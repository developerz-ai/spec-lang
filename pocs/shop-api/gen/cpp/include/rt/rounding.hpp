// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The six ways from an exact number to a whole one.
#ifndef RT_ROUNDING_HPP
#define RT_ROUNDING_HPP

#include "rt/collections.hpp"
#include "rt/value.hpp"

namespace rt {

// To minus infinity, to plus infinity, to zero, from zero, to the nearest with a half to the even one, to the nearest
// with a half from zero.
enum class Rounding { floor, ceil, trunc, away, half_even, half_away };
Text show(Rounding how);

// The exact quotient, rounded. A zero divisor fails DivByZero.
Int div(Int a, Int b, Rounding how);
// `count` numbers that sum to `whole`: each is their quotient cut off, and the first ones, as many as are left over, one
// further from zero. No parts fail DivByZero; fewer stop E-CLAIM, and more than ten million E-RUNTIME.
List<Int> split(Int whole, Int count);

namespace detail {
[[noreturn]] void too_large();
// How far a number is from zero.
constexpr uint128 size_of(Int n) {
  const auto bits = static_cast<uint128>(n.value());
  return n < Int{0} ? -bits : bits;
}
// The number of this sign and size.
Int with_sign(bool negative, uint128 size);
// The number of this sign and the size `whole + rest / of`, where rest < of.
Int rounded(bool negative, uint128 whole, uint128 rest, uint128 of, Rounding how);
}  // namespace detail

}  // namespace rt

#endif  // RT_ROUNDING_HPP
