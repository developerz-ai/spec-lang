// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/bytes.hpp"

#include <algorithm>
#include <cstring>

#include "rt/text.hpp"

namespace rt {

namespace {
std::ptrdiff_t offset(const Bytes& bytes, Int count) {
  const Int most = size(bytes);
  return static_cast<std::ptrdiff_t>(clamp(count, 0, most).to_long());
}
}  // namespace

std::strong_ordering operator<=>(const Bytes& a, const Bytes& b) {
  const std::size_t both = std::min(a.data.size(), b.data.size());
  const int way = both == 0 ? 0 : std::memcmp(a.data.data(), b.data.data(), both);
  return way != 0 ? way <=> 0 : a.data.size() <=> b.data.size();
}

Text show(const Bytes& bytes) {
  static constexpr std::string_view hex = "0123456789abcdef";
  Text out = "b\"";
  for (const std::uint8_t byte : bytes.data) {
    const char c = static_cast<char>(byte);
    if (c == '"' || c == '\\') {
      out += {'\\', c};
    } else if (c == '\n') {
      out += "\\n";
    } else if (c == '\t') {
      out += "\\t";
    } else if (byte >= ' ' && byte <= '~') {
      out += c;
    } else {
      out += {'\\', 'x', hex[byte >> 4], hex[byte & 0xf]};
    }
  }
  return out + "\"";
}

Int at(const Bytes& bytes, Int index) {
  const std::size_t i = index.index(bytes.data.size());
  if (i == bytes.data.size()) missing();
  return bytes.data[i];
}

Bytes take(const Bytes& bytes, Int count) {
  return {{bytes.data.begin(), bytes.data.begin() + offset(bytes, count)}};
}

Bytes drop(const Bytes& bytes, Int count) {
  return {{bytes.data.begin() + offset(bytes, count), bytes.data.end()}};
}

Text to_text(const Bytes& bytes) {
  Text text{bytes.data.begin(), bytes.data.end()};
  if (!unicode::is_well_formed(text)) fail("NotText");
  return text;
}

List<Int> list(const Bytes& bytes) {
  return {bytes.data.begin(), bytes.data.end()};
}

Bytes to_bytes(const List<Int>& items) {
  Bytes out;
  out.data.reserve(items.size());
  for (const Int item : items) {
    claim(item >= Int{0} && item <= Int{255}, "a byte");
    out.data.push_back(static_cast<std::uint8_t>(item.value()));
  }
  return out;
}

Bytes to_bytes(Int n, int count, Order order) {
  Bytes out;
  int128 left = n.value();
  // Past the number itself there is only its sign, which a shift to the right keeps.
  for (int i = 0; i < count; ++i) {
    out.data.push_back(static_cast<std::uint8_t>(left & 0xff));
    left >>= 8;
  }
  if (order == Order::big) std::ranges::reverse(out.data);
  return out;
}

Int to_int(const Bytes& bytes, Order order, bool is_signed) {
  int128 n = 0;
  const auto add = [&](std::uint8_t byte) {
    n = (n << 8) | byte;
  };
  if (order == Order::big) {
    std::ranges::for_each(bytes.data, add);
  } else {
    std::for_each(bytes.data.rbegin(), bytes.data.rend(), add);
  }
  const std::size_t bits = 8 * bytes.data.size();
  const bool below = is_signed && bits > 0 && ((n >> (bits - 1)) & 1) != 0;
  return Int::wide(below ? n - (int128{1} << bits) : n);
}

Bytes to_bytes(const Text& text) {
  return {{text.begin(), text.end()}};
}

}  // namespace rt
