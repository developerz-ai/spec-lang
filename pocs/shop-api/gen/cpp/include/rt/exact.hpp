// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// An exact fraction: a decimal nobody has rounded yet. Every answer is exact; one whose reduced parts leave 128 bits
// stops E-RUNTIME.
#ifndef RT_EXACT_HPP
#define RT_EXACT_HPP

#include "rt/rounding.hpp"

namespace rt {

class Exact {
 public:
  constexpr Exact() = default;
  // n / 10^scale.
  static Exact of(Int n, int scale = 0);

  friend Exact operator+(const Exact& a, const Exact& b);
  friend Exact operator-(const Exact& a, const Exact& b);
  friend Exact operator*(const Exact& a, const Exact& b);
  // A zero divisor fails DivByZero.
  friend Exact operator/(const Exact& a, const Exact& b);
  friend Exact operator-(const Exact& a) {
    return Exact{} - a;
  }
  friend std::strong_ordering operator<=>(const Exact& a, const Exact& b);
  friend constexpr bool operator==(const Exact&, const Exact&) = default;

  // `1.075` where the decimal has an end, else `1/3`.
  friend Text show(const Exact& value);
  friend Int round(const Exact& value, int scale, Rounding how);

 private:
  constexpr Exact(Int num, Int den) : num_(num), den_(den) {}
  // `b` with the sign it is given: a numerator of -2^127 has no opposite.
  static Exact sum(const Exact& a, const Exact& b, bool b_below);
  // (a / p) * (b / q).
  static Exact product(bool negative, uint128 a, uint128 b, uint128 p, uint128 q);
  bool ends() const;

  // Reduced, the denominator above 0, so equal values have equal parts.
  Int num_ = 0;
  Int den_ = 1;
};

// value * 10^scale, rounded: a decimal of that scale.
Int round(const Exact& value, int scale, Rounding how);
Exact abs(const Exact& value);
// A negative exponent stops E-CLAIM.
Exact pow(Exact base, Int exponent);
// The value pulled into lo..=hi; `lo` above `hi` stops E-TYPE-MISMATCH.
Exact clamp(const Exact& value, const Exact& lo, const Exact& hi);

}  // namespace rt

#endif  // RT_EXACT_HPP
