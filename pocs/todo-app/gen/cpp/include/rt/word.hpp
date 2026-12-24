// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Integers of a fixed width: `u8` to `i64` are std::uint8_t to std::int64_t. The language computes with them in Int and
// comes back checked; `+% -% *%` wrap in the width of the word.
#ifndef RT_WORD_HPP
#define RT_WORD_HPP

#include <concepts>
#include <cstdint>
#include <limits>
#include <type_traits>

#include "rt/value.hpp"

namespace rt {

// The number as a word; one that does not fit stops E-CLAIM.
template <Word W>
W to_word(Int n) {
  claim(n >= Int{std::numeric_limits<W>::min()} && n <= Int{std::numeric_limits<W>::max()}, "a machine word");
  return static_cast<W>(n.value());
}
// The low bits of the number.
template <Word W>
constexpr W wrap(Int n) {
  return static_cast<W>(static_cast<uint128>(n.value()));
}

namespace detail {
// Unsigned and no narrower than `unsigned`: nothing smaller is computed with, and nothing here overflows.
template <Word W>
using Bits = std::common_type_t<unsigned, std::make_unsigned_t<W>>;
}  // namespace detail

template <Word W>
constexpr W wrapping_add(W a, W b) {
  return static_cast<W>(static_cast<detail::Bits<W>>(a) + static_cast<detail::Bits<W>>(b));
}
template <Word W>
constexpr W wrapping_sub(W a, W b) {
  return static_cast<W>(static_cast<detail::Bits<W>>(a) - static_cast<detail::Bits<W>>(b));
}
template <Word W>
constexpr W wrapping_mul(W a, W b) {
  return static_cast<W>(static_cast<detail::Bits<W>>(a) * static_cast<detail::Bits<W>>(b));
}
// A negative exponent stops E-CLAIM.
template <Word W>
W wrapping_pow(W base, Int exponent) {
  if (exponent < Int{0}) stop("E-CLAIM", "`^` with a negative exponent");
  detail::Bits<W> square = static_cast<detail::Bits<W>>(base);
  detail::Bits<W> out = 1;
  for (int128 left = exponent.value(); left > 0; left /= 2) {
    if (left % 2 == 1) out *= square;
    square *= square;
  }
  return static_cast<W>(out);
}

namespace detail {
// How far a word is shifted; a count outside of its bits stops E-CLAIM.
template <Word W>
int shift(Int count) {
  claim(count >= Int{0} && count < Int{std::numeric_limits<std::make_unsigned_t<W>>::digits}, "a count of bits");
  return static_cast<int>(count.to_long());
}
}  // namespace detail

// word * 2^count, wrapped.
template <Word W>
W wrapping_shl(W word, Int count) {
  return static_cast<W>(static_cast<detail::Bits<W>>(word) << detail::shift<W>(count));
}
// floor(word / 2^count): it keeps the sign.
template <Word W>
W wrapping_shr(W word, Int count) {
  return static_cast<W>(word >> detail::shift<W>(count));
}
// The same of a word that is kept as an Int.
Int wrapping_shr(Int word, Int count, int bits);

// The low `bits` bits: how many zeros below the lowest 1, above the highest, and how many 1s. Of 0, `bits` zeros.
Int trailing_zeros(Int n, int bits);
Int leading_zeros(Int n, int bits);
Int count_ones(Int n, int bits);

// `200u8`.
template <Word W>
Text show(W word) {
  return to_string(word) + (std::signed_integral<W> ? "i" : "u") + std::to_string(8 * sizeof(W));
}

}  // namespace rt

#endif  // RT_WORD_HPP
