// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/chance.hpp"

#include <cstdint>
#include <random>
#include <utility>

namespace rt {

namespace {

constexpr std::uint64_t kHalf = std::uint64_t{1} << 32;

// Two words: those of the world, which go on where the last draw ended, or the system's.
uint128 two_words(Waiting& ctx) {
  if (ctx.between.is_app) return uint128{system_word()} << 64 | system_word();
  Counters numbers = ctx.counters();
  Rng words{static_cast<std::uint64_t>(numbers.words.value())};
  const uint128 high = words.next();
  const uint128 both = high << 64 | words.next();
  numbers.words = Int{words.state()};
  ctx.set_counters(numbers);
  return both;
}

}  // namespace

Id fresh_id(Waiting& ctx) {
  Counters numbers = ctx.counters();
  if (numbers.ids >= Int{kHalf}) stop("E-RUNTIME", "2^32 fresh ids were taken");
  const auto n = static_cast<std::uint64_t>(numbers.ids.value());
  const auto low = static_cast<std::uint64_t>(numbers.seed.value()) & (kHalf - 1);
  numbers.ids = numbers.ids + 1_i;
  ctx.set_counters(numbers);
  return {Int{kHalf + (((n ^ low) * 0x9E3779B1) & (kHalf - 1))}};
}

Int random_int(Waiting& ctx, const Range& range) {
  if (range.inclusive ? range.hi < range.lo : range.hi <= range.lo) stop("E-CLAIM", "a number of an empty range");
  const Int last = range.inclusive ? range.hi : range.hi - 1_i;
  return within(range.lo, last, two_words(ctx));
}

Token random_token(Waiting& ctx) {
  Text digits(32, '0');
  uint128 word = two_words(ctx);
  for (std::size_t i = digits.size(); i > 0; --i, word >>= 4) {
    digits[i - 1] = "0123456789abcdef"[static_cast<std::size_t>(word & 0xF)];
  }
  return {std::move(digits)};
}

std::uint64_t system_word() {
  std::random_device chance;
  std::uniform_int_distribution<std::uint64_t> word;
  return word(chance);
}

}  // namespace rt
