// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The numbers of a seed, those of `spec-lang test`: SplitMix64, and seeds from FNV-1a of the check's name.
#pragma once

#include <cstdint>
#include <string_view>

#include "rt/value.hpp"

namespace rt::test {

class Rng {
 public:
  explicit Rng(std::uint64_t seed) : state_(seed) {}
  std::uint64_t next();
  // Uniform in 0..n (0 when n is 0).
  std::uint64_t below(std::uint64_t n) {
    return n == 0 ? 0 : next() % n;
  }
  // In lo..=hi: two draws make a 128-bit number, high first, modulo the span.
  Int between(Int lo, Int hi);
  bool chance(std::uint64_t num, std::uint64_t den) {
    return below(den) < num;
  }

 private:
  std::uint64_t state_;
};

// The seed of run `index` of the check `name`.
std::uint64_t seed_for(std::uint64_t base, std::string_view name, std::uint64_t index);

}  // namespace rt::test
