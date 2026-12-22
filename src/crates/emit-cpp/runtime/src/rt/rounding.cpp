#include "rt/rounding.hpp"

#include <array>

namespace rt {

Text show(Rounding how) {
  static constexpr std::array names{"floor", "ceil", "trunc", "away", "half_even", "half_away"};
  return names.at(static_cast<std::size_t>(how));
}

namespace detail {

void too_large() {
  throw Stop{"E-RUNTIME", "a number beyond the 128-bit range of this runtime"};
}

Int with_sign(bool negative, uint128 size) {
  constexpr uint128 most = static_cast<uint128>(1) << 127;
  if (size > (negative ? most : most - 1)) too_large();
  return Int::wide(static_cast<int128>(negative ? -size : size));
}

Int rounded(bool negative, uint128 whole, uint128 rest, uint128 of, Rounding how) {
  const auto half = rest <=> of - rest;
  const bool up = rest != 0 && [&] {
    switch (how) {
      case Rounding::floor:
        return negative;
      case Rounding::ceil:
        return !negative;
      case Rounding::trunc:
        return false;
      case Rounding::away:
        return true;
      case Rounding::half_even:
        return half > 0 || (half == 0 && whole % 2 == 1);
      case Rounding::half_away:
        return half >= 0;
    }
    return false;
  }();
  if (up && whole + 1 == 0) too_large();
  return with_sign(negative, up ? whole + 1 : whole);
}

}  // namespace detail

Int div(Int a, Int b, Rounding how) {
  if (b == Int{0}) fail("DivByZero");
  const uint128 x = detail::size_of(a);
  const uint128 y = detail::size_of(b);
  return detail::rounded((a < Int{0}) != (b < Int{0}), x / y, x % y, y, how);
}

}  // namespace rt
