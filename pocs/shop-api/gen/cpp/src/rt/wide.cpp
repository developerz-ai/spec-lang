// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/wide.hpp"

namespace rt::detail {

Wide Wide::product(uint128 a, uint128 b) {
  constexpr uint128 half = (static_cast<uint128>(1) << 64) - 1;
  const uint128 low = (a & half) * (b & half);
  const uint128 left = (a >> 64) * (b & half);
  const uint128 right = (a & half) * (b >> 64);
  const uint128 middle = (low >> 64) + (left & half) + (right & half);
  return {(a >> 64) * (b >> 64) + (left >> 64) + (right >> 64) + (middle >> 64), (middle << 64) | (low & half)};
}

std::pair<Wide, uint128> Wide::over(uint128 d) const {
  if (high == 0) return {{0, low / d}, low % d};
  uint128 quotient = 0;
  uint128 left = high % d;
  for (int bit = 127; bit >= 0; --bit) {
    const bool carry = (left >> 127) != 0;
    left = (left << 1) | ((low >> bit) & 1);
    quotient <<= 1;
    if (carry || left >= d) {
      left -= d;
      quotient |= 1;
    }
  }
  return {{high / d, quotient}, left};
}

}  // namespace rt::detail
