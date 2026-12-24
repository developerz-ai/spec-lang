// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The numbers of a seed, those of `spec-lang test`: SplitMix64.
#ifndef RT_RANDOM_HPP
#define RT_RANDOM_HPP

#include <cstdint>

#include "rt/int.hpp"

namespace rt {

// The number of lo..=hi that so many random bits are.
inline Int within(Int lo, Int hi, uint128 bits) {
  const auto low = static_cast<uint128>(lo.value());
  // Of the whole of Int it is 2^128, which is 0 here: every number is in it.
  const uint128 span = static_cast<uint128>(hi.value()) - low + 1;
  return Int::wide(static_cast<int128>(low + (span == 0 ? bits : bits % span)));
}

class Rng {
 public:
  explicit Rng(std::uint64_t seed) : state_(seed) {}
  std::uint64_t next() {
    state_ += 0x9E3779B97F4A7C15ULL;
    std::uint64_t z = state_;
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
  }
  // Uniform in 0..n (0 when n is 0).
  std::uint64_t below(std::uint64_t n) {
    return n == 0 ? 0 : next() % n;
  }
  // In lo..=hi: two draws make a 128-bit number, high first, modulo the span.
  Int between(Int lo, Int hi) {
    return hi <= lo ? lo : within(lo, hi);
  }
  // The same, with two draws also where there is one number to draw.
  Int within(Int lo, Int hi) {
    const uint128 high = next();
    return rt::within(lo, hi, (high << 64) | next());
  }
  bool chance(std::uint64_t num, std::uint64_t den) {
    return below(den) < num;
  }
  // Where the numbers after the last begin.
  std::uint64_t state() const {
    return state_;
  }

 private:
  std::uint64_t state_;
};

}  // namespace rt

#endif  // RT_RANDOM_HPP
