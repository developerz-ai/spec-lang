// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/float.hpp"

#include <array>
#include <charconv>
#include <span>

#include "rt/budget.hpp"
#include "rt/wide.hpp"

namespace rt {

Float Float::ratio(Int a, Int b) {
  const double sign = (a < Int{0}) != (b < Int{0}) ? -1 : 1;
  if (b == Int{0}) return Float{sign * (a == Int{0} ? 0.0 : 1.0) / 0.0};
  if (a == Int{0}) return Float{};
  const uint128 x = detail::size_of(a);
  const uint128 y = detail::size_of(b);
  const auto zeros = [](uint128 n) {
    const auto high = static_cast<std::uint64_t>(n >> 64);
    return high != 0 ? std::countl_zero(high) : 64 + std::countl_zero(static_cast<std::uint64_t>(n));
  };
  // With both moved up to bit 127 the quotient has 64 bits or 65: more than a Float keeps, so its last bit can stand
  // for all that is left, and the conversion rounds once.
  const auto [quotient, left] = detail::Wide::product(x << zeros(x), static_cast<uint128>(1) << 64).over(y << zeros(y));
  const uint128 digits = quotient.low | (left != 0 ? 1 : 0);
  return Float{sign * std::ldexp(static_cast<double>(digits), zeros(y) - zeros(x) - 64)};
}

Text show(Float x) {
  const double size = std::abs(x.value());
  if (std::isnan(size)) return "nan";
  Text out = x < Float{} ? "-" : "";
  if (std::isinf(size)) return out + "inf";
  if (size == 0) return "0.0";
  std::array<char, 32> buffer;
  const char* const end =
      std::to_chars(buffer.data(), buffer.data() + buffer.size(), size, std::chars_format::scientific).ptr;
  const std::string_view written{buffer.data(), end};
  const std::size_t e = written.find('e');
  Text digits{written.substr(0, 1)};
  if (e > 2) digits += written.substr(2, e - 2);
  int exponent = 0;
  const std::size_t number = written[e + 1] == '+' ? e + 2 : e + 1;
  std::from_chars(written.data() + number, end, exponent);
  // Written out from 0.000001 up to 21 digits before the point.
  if (exponent < -6 || exponent > 20) {
    out += digits.substr(0, 1);
    if (digits.size() > 1) out += "." + digits.substr(1);
    return out + "e" + std::to_string(exponent);
  }
  if (exponent < 0) return out + "0." + Text(static_cast<std::size_t>(-exponent - 1), '0') + digits;
  const auto whole = static_cast<std::size_t>(exponent) + 1;
  if (digits.size() <= whole) return out + digits + Text(whole - digits.size(), '0') + ".0";
  return out + digits.substr(0, whole) + "." + digits.substr(whole);
}

Float pow(Float base, Int exponent) {
  if (exponent < Int{0}) stop("E-CLAIM", "`^` with a negative exponent");
  Float out{1.0};
  for (Int i; i < exponent; i = i + Int{1}) {
    tick();
    out = out * base;
  }
  return out;
}

Int round(Float x, Rounding how) {
  if (!std::isfinite(x.value())) fail("NotFinite");
  const bool negative = x < Float{};
  double whole = 0;
  const double rest = std::modf(std::abs(x.value()), &whole);
  // Every double below 2^128 is a whole number of 128 bits and a fraction.
  if (whole >= std::ldexp(1.0, 128)) detail::too_large();
  // What is cut off, in quarters: only how it stands to a half counts.
  const int quarters = rest == 0 ? 0 : rest < 0.5 ? 1 : rest == 0.5 ? 2 : 3;
  return detail::rounded(negative, static_cast<uint128>(whole), static_cast<uint128>(quarters), 4, how);
}

namespace {
Float sum_of(std::span<const Float> xs) {
  if (xs.empty()) return {};
  if (xs.size() == 1) return xs.front();
  const std::size_t half = std::bit_ceil(xs.size()) / 2;
  return sum_of(xs.first(half)) + sum_of(xs.subspan(half));
}
}  // namespace

Float sum(const List<Float>& xs) {
  return sum_of(xs);
}

Float clamp(Float value, Float lo, Float hi) {
  if (lo > hi) stop("E-TYPE-MISMATCH", "`float.clamp` does not apply when lo is above hi");
  return value < lo ? lo : (value > hi ? hi : value);
}

}  // namespace rt
