// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `Bytes`: a value of its own beside Text and List. Ordered byte by byte, a prefix first.
#ifndef RT_BYTES_HPP
#define RT_BYTES_HPP

#include <cstdint>
#include <span>

#include "rt/value.hpp"

namespace rt {

struct Bytes {
  std::vector<std::uint8_t> data = {};

  // Not that of the vector: written into its caller, GCC 13 takes it for a read past the end of an object.
  friend std::strong_ordering operator<=>(const Bytes& a, const Bytes& b);
  friend bool operator==(const Bytes&, const Bytes&) = default;
  friend Bytes operator+(Bytes a, const Bytes& b) {
    a.data.insert(a.data.end(), b.data.begin(), b.data.end());
    return a;
  }
  // `b"ab\x00"`: ASCII that prints as it is, `\"`, `\\`, `\n`, `\t`, any other byte `\xNN`.
  friend Text show(const Bytes& bytes);
};

enum class Order { big, little };

inline Int size(const Bytes& bytes) {
  return Int::of_size(bytes.data.size());
}
// The byte at `index`; outside fails Missing.
Int at(const Bytes& bytes, Int index);
// The first bytes, or all but the first; a negative count is 0.
Bytes take(const Bytes& bytes, Int count);
Bytes drop(const Bytes& bytes, Int count);
// Strict UTF-8; anything else fails NotText.
Text to_text(const Bytes& bytes);
List<Int> list(const Bytes& bytes);
// An item that is no byte stops E-CLAIM.
Bytes to_bytes(const List<Int>& items);
// The low `count` bytes of the number, two's complement.
Bytes to_bytes(Int n, int count, Order order);
// The number these at most eight bytes are.
Int to_int(const Bytes& bytes, Order order, bool is_signed);
// The UTF-8 of a text.
Bytes to_bytes(const Text& text);

}  // namespace rt

#endif  // RT_BYTES_HPP
