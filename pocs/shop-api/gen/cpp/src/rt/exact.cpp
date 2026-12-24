// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/exact.hpp"

#include <utility>

#include "rt/wide.hpp"

namespace rt {

using detail::size_of;
using detail::Wide;
using detail::with_sign;

namespace {

uint128 gcd(uint128 a, uint128 b) {
  while (b != 0) a = std::exchange(b, a % b);
  return a;
}

uint128 times(uint128 a, uint128 b) {
  uint128 out = 0;
  if (__builtin_mul_overflow(a, b, &out)) detail::too_large();
  return out;
}

uint128 narrow(const Wide& n) {
  const auto fits = n.narrow();
  if (!fits) detail::too_large();
  return *fits;
}

// The next digit after the point of rest / den, which is below 1, and what is left after it.
std::pair<uint128, uint128> digit(uint128 rest, uint128 den) {
  const auto [next, left] = Wide::product(rest, 10).over(den);
  return {next.low, left};
}

}  // namespace

Exact Exact::of(Int n, int scale) {
  // Ten is two times five, and each cancels by itself: a denominator that fits is found also where 10^scale does not.
  uint128 num = size_of(n);
  if (num == 0) return {};
  int twos = scale;
  int fives = scale;
  for (; twos > 0 && num % 2 == 0; --twos) num /= 2;
  for (; fives > 0 && num % 5 == 0; --fives) num /= 5;
  uint128 den = 1;
  for (; twos > 0; --twos) den = times(den, 2);
  for (; fives > 0; --fives) den = times(den, 5);
  return {with_sign(n < Int{0}, num), with_sign(false, den)};
}

Exact Exact::sum(const Exact& a, const Exact& b, bool b_below) {
  const uint128 p = size_of(a.den_);
  const uint128 q = size_of(b.den_);
  const uint128 shared = gcd(p, q);
  const Wide x = Wide::product(size_of(a.num_), q / shared);
  const Wide y = Wide::product(size_of(b.num_), p / shared);
  const bool a_below = a.num_ < Int{0};
  const Wide size = a_below == b_below ? x + y : x < y ? y - x : x - y;
  // All that can still cancel is a divisor of what the denominators share.
  const uint128 cut = gcd(size.over(shared).second, shared);
  return {with_sign(x < y ? b_below : a_below, narrow(size.over(cut).first)),
          with_sign(false, times(p / shared, q / cut))};
}

Exact operator+(const Exact& a, const Exact& b) {
  return Exact::sum(a, b, b.num_ < Int{0});
}

Exact operator-(const Exact& a, const Exact& b) {
  return Exact::sum(a, b, b.num_ > Int{0});
}

// (a / p) * (b / q): what cancels does so first, so a product that does not fit is an answer that does not.
Exact Exact::product(bool negative, uint128 a, uint128 b, uint128 p, uint128 q) {
  const uint128 left = gcd(a, q);
  const uint128 right = gcd(b, p);
  return {with_sign(negative, times(a / left, b / right)), with_sign(false, times(p / right, q / left))};
}

Exact operator*(const Exact& a, const Exact& b) {
  const bool negative = (a.num_ < Int{0}) != (b.num_ < Int{0});
  return Exact::product(negative, size_of(a.num_), size_of(b.num_), size_of(a.den_), size_of(b.den_));
}

Exact operator/(const Exact& a, const Exact& b) {
  if (b.num_ == Int{0}) fail("DivByZero");
  const bool negative = (a.num_ < Int{0}) != (b.num_ < Int{0});
  return Exact::product(negative, size_of(a.num_), size_of(b.den_), size_of(a.den_), size_of(b.num_));
}

std::strong_ordering operator<=>(const Exact& a, const Exact& b) {
  const bool a_below = a.num_ < Int{0};
  const bool b_below = b.num_ < Int{0};
  if (a_below != b_below) return a_below ? std::strong_ordering::less : std::strong_ordering::greater;
  const Wide x = Wide::product(size_of(a.num_), size_of(b.den_));
  const Wide y = Wide::product(size_of(b.num_), size_of(a.den_));
  return a_below ? y <=> x : x <=> y;
}

bool Exact::ends() const {
  uint128 den = size_of(den_);
  while (den % 2 == 0) den /= 2;
  while (den % 5 == 0) den /= 5;
  return den == 1;
}

Text show(const Exact& value) {
  if (!value.ends()) return to_string(value.num_) + "/" + to_string(value.den_);
  const uint128 den = size_of(value.den_);
  const uint128 size = size_of(value.num_);
  Text out = value.num_ < Int{0} ? "-" : "";
  // The whole part of the least number is 2^127, which has no Int of its own; its denominator is 1.
  out += den == 1 ? to_string(value.num_).substr(out.size()) : to_string(with_sign(false, size / den));
  uint128 rest = size % den;
  if (rest != 0) out += '.';
  while (rest != 0) {
    const auto [next, left] = digit(rest, den);
    out += static_cast<char>('0' + static_cast<int>(next));
    rest = left;
  }
  return out;
}

Int round(const Exact& value, int scale, Rounding how) {
  const uint128 den = size_of(value.den_);
  uint128 whole = size_of(value.num_) / den;
  uint128 rest = size_of(value.num_) % den;
  for (int i = 0; i < scale; ++i) {
    const auto [next, left] = digit(rest, den);
    whole = times(whole, 10);
    if (__builtin_add_overflow(whole, next, &whole)) detail::too_large();
    rest = left;
  }
  return detail::rounded(value.num_ < Int{0}, whole, rest, den, how);
}

Exact abs(const Exact& value) {
  return value < Exact{} ? -value : value;
}

Exact pow(Exact base, Int exponent) {
  if (exponent < Int{0}) stop("E-CLAIM", "`^` with a negative exponent");
  Exact out = Exact::of(1);
  for (int128 left = exponent.value(); left > 0;) {
    if (left % 2 == 1) out = out * base;
    left /= 2;
    if (left > 0) base = base * base;
  }
  return out;
}

Exact clamp(const Exact& value, const Exact& lo, const Exact& hi) {
  if (lo > hi) stop("E-TYPE-MISMATCH", "`exact.clamp` does not apply when lo is above hi");
  return value < lo ? lo : (value > hi ? hi : value);
}

}  // namespace rt
