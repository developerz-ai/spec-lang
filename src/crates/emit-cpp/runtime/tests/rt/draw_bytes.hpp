// The draws of `Bytes`, of `Bytes[1..=16]`, and of what the parts of a layout share.
#ifndef RT_DRAW_BYTES_HPP
#define RT_DRAW_BYTES_HPP

#include <algorithm>
#include <cstdint>
#include <vector>

#include "rt/bytes.hpp"
#include "rt/draw.hpp"

namespace rt::test {

namespace detail {
inline std::uint8_t draw_byte(Rng& rng) {
  return static_cast<std::uint8_t>(rng.below(256));
}
}  // namespace detail

// As many as a collection has items: all 0, all 255, or any.
inline Bytes draw_bytes(Draws& g) {
  Bytes out;
  auto n = g.open();
  g.close();
  const auto way = g.rng.below(8);
  for (; n > 0; --n) {
    out.data.push_back(way == 0 ? std::uint8_t{0} : way == 1 ? std::uint8_t{255} : detail::draw_byte(g.rng));
  }
  return out;
}

// The bytes with a size in lo..=hi: cut, or they go on with one to eight others over and over.
inline Bytes sized_bytes(Draws& g, Bytes bytes, std::uint64_t lo, std::uint64_t hi) {
  const std::size_t has = bytes.data.size();
  const std::size_t n = g.fitted(has, lo, hi);
  if (n <= has) {
    bytes.data.resize(n);
    return bytes;
  }
  std::vector<std::uint8_t> more;
  for (auto left = 1 + g.rng.below(8); left > 0; --left) more.push_back(detail::draw_byte(g.rng));
  bytes.data.reserve(n);
  for (std::size_t i = 0; i < n - has; ++i) bytes.data.push_back(more[i % more.size()]);
  return bytes;
}

// How many there are of what a field of a layout counts, `each` so large, where `left` bytes have room for them: for as
// many as anybody likes of what takes none. Takes theirs away.
inline std::uint64_t draw_count(Draws& g, std::uint64_t& left, std::uint64_t each, std::uint64_t most) {
  const std::uint64_t size = g.open();
  g.close();
  const std::uint64_t fits = each == 0 ? most : left / each;
  const std::uint64_t n = std::min({size, fits, most});
  left -= n * each;
  return n;
}

// So many items of one collection.
template <class T, class F>
List<T> draw_items(Draws& g, std::uint64_t n, F&& item) {
  List<T> out;
  g.enclose();
  for (; n > 0; --n) out.push_back(item());
  g.close();
  return out;
}

}  // namespace rt::test

#endif  // RT_DRAW_BYTES_HPP
