// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `Float`: IEEE binary64 with one NaN and one zero, in a total order that puts NaN last. Arithmetic rounds to the
// nearest, a half to the even one; it is never fused (CMakeLists.txt) and never reordered.
#ifndef RT_FLOAT_HPP
#define RT_FLOAT_HPP

#include <bit>
#include <cmath>
#include <cstdint>
#include <limits>

#include "rt/rounding.hpp"

namespace rt {

class Float {
 public:
  constexpr Float() = default;
  // The NaN and the zero of the language, whichever `x` is: equal values have equal bits.
  constexpr explicit Float(double x) : x_(x != x ? std::numeric_limits<double>::quiet_NaN() : x == 0 ? 0.0 : x) {}
  // The Float nearest to the exact a / b, a half to the even one. A zero `b` gives inf, -inf or NaN by the sign of `a`.
  static Float ratio(Int a, Int b);

  constexpr double value() const {
    return x_;
  }

  friend constexpr Float operator+(Float a, Float b) {
    return Float{a.x_ + b.x_};
  }
  friend constexpr Float operator-(Float a, Float b) {
    return Float{a.x_ - b.x_};
  }
  friend constexpr Float operator*(Float a, Float b) {
    return Float{a.x_ * b.x_};
  }
  friend Float operator/(Float a, Float b) {
    return Float{a.x_ / b.x_};
  }
  friend constexpr Float operator-(Float a) {
    return Float{-a.x_};
  }
  friend constexpr std::strong_ordering operator<=>(Float a, Float b) {
    return std::strong_order(a.x_, b.x_);
  }
  friend constexpr bool operator==(Float a, Float b) {
    return std::bit_cast<std::uint64_t>(a.x_) == std::bit_cast<std::uint64_t>(b.x_);
  }

 private:
  double x_ = 0;
};

// The fewest digits that read back: `0.1`, `100.0`, `1.5e-7`, `nan`, `-inf`.
Text show(Float x);
inline Float abs(Float x) {
  return Float{std::abs(x.value())};
}
// Correctly rounded; of a negative number, NaN.
inline Float sqrt(Float x) {
  return Float{std::sqrt(x.value())};
}
// 1.0, then `exponent` times multiplied by `base`. A negative exponent stops E-CLAIM.
Float pow(Float base, Int exponent);
// The value pulled into lo..=hi, NaN above every other; `lo` above `hi` stops E-TYPE-MISMATCH.
Float clamp(Float value, Float lo, Float hi);
// The exact value, rounded. NaN and the infinities fail NotFinite.
Int round(Float x, Rounding how);
// 0.0 when empty; else sum(first m) + sum(rest), `m` the largest power of two below the size.
Float sum(const List<Float>& xs);

}  // namespace rt

#endif  // RT_FLOAT_HPP
