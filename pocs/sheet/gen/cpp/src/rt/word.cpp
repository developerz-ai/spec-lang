// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/word.hpp"

#include <bit>

namespace rt {

namespace {
// A word has 64 bits at most.
std::uint64_t low(Int n, int bits) {
  const auto word = wrap<std::uint64_t>(n);
  return bits >= 64 ? word : word & ((std::uint64_t{1} << bits) - 1);
}
}  // namespace

Int trailing_zeros(Int n, int bits) {
  const std::uint64_t word = low(n, bits);
  return word == 0 ? bits : std::countr_zero(word);
}
Int leading_zeros(Int n, int bits) {
  return std::countl_zero(low(n, bits)) - (64 - bits);
}
Int count_ones(Int n, int bits) {
  return std::popcount(low(n, bits));
}

Int wrapping_shr(Int word, Int count, int bits) {
  claim(count >= Int{0} && count < Int{bits}, "a count of bits");
  return Int::wide(word.value() >> static_cast<int>(count.to_long()));
}

}  // namespace rt
