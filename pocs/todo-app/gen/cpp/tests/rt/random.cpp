// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/random.hpp"

#include <bit>

#include "rt/digest.hpp"

namespace rt::test {

std::uint64_t Rng::next() {
  state_ += 0x9E3779B97F4A7C15ULL;
  std::uint64_t z = state_;
  z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
  z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
  return z ^ (z >> 31);
}

Int Rng::between(Int lo, Int hi) {
  if (hi <= lo) return lo;
  const uint128 span = static_cast<uint128>(hi.value() - lo.value()) + 1;
  const uint128 high = next();
  const uint128 r = ((high << 64) | next()) % span;
  return Int::wide(lo.value() + static_cast<int128>(r));
}

std::uint64_t seed_for(std::uint64_t base, std::string_view name, std::uint64_t index) {
  Rng rng{fnv1a(kFnvOffset, name) ^ std::rotl(base, 17) ^ (index * 0x9E3779B97F4A7C15ULL)};
  return rng.next();
}

}  // namespace rt::test
