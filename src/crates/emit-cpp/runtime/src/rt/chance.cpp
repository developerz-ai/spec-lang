#include "rt/chance.hpp"

#include <cstdint>
#include <utility>

namespace rt {

namespace {

constexpr std::uint64_t kHalf = std::uint64_t{1} << 32;

// Draws from the words of the world, which go on where the last draw ended.
template <class F>
auto drawn(Waiting& ctx, F&& draw) {
  Counters numbers = ctx.counters();
  Rng words{static_cast<std::uint64_t>(numbers.words.value())};
  auto value = draw(words);
  numbers.words = Int{words.state()};
  ctx.set_counters(numbers);
  return value;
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
  return drawn(ctx, [&](Rng& words) { return words.within(range.lo, last); });
}

Token random_token(Waiting& ctx) {
  Text digits(32, '0');
  drawn(ctx, [&](Rng& words) {
    for (std::size_t half = 0; half < 2; ++half) {
      std::uint64_t word = words.next();
      for (std::size_t i = 16; i > 0; --i, word >>= 4) digits[half * 16 + i - 1] = "0123456789abcdef"[word & 0xF];
    }
    return unit;
  });
  return {std::move(digits)};
}

}  // namespace rt
