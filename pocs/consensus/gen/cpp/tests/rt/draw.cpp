// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/draw.hpp"

#include <algorithm>
#include <array>
#include <bit>
#include <iterator>
#include <string_view>

#include "rt/text.hpp"

namespace rt::test {

namespace {

// Where a machine word or a double breaks: 2 to these.
constexpr std::array<int, 9> kEdges = {7, 8, 15, 16, 31, 32, 53, 63, 64};

constexpr std::string_view kWord = "abcdefghijklmnopqrstuvwxyz0123456789-ABZ";

constexpr std::array<char32_t, 37> kMix = {
    U'a',  U'Z',  U' ',   U'\t',   U'\n',   U'\r',  U'\0',  0xE9, U'e', 0x301,  0xDF,   0x130,  0x3A3,
    0x3C2, 0x1C5, 0x4E2D, 0x1F600, 0x1F469, 0x200D, 0x3000, 0x85, 0xA0, 0x200B, 0x2028, 0xFEFF, 0x7F,
    0x1,   U'"',  U'\'',  U'\\',   U'{',    U'}',   U'#',   U'-', U'/', U'%',   0x663,
};

constexpr std::array<std::string_view, 8> kSeparators = {" ", ",", "\n", "-", ".", "/", ":", ", "};

// `t` with every ASCII letter in the other case, with one character more, or with one less.
Text like(Rng& rng, Text t) {
  const auto way = rng.below(4);
  if (way < 2) {
    for (char& c : t) {
      const bool lower = c >= 'a' && c <= 'z';
      if (lower || (c >= 'A' && c <= 'Z')) c = static_cast<char>(c ^ 0x20);
    }
  } else if (way == 2) {
    t.push_back(std::string_view{" a0"}[rng.below(3)]);
  } else {
    // Of its last character every byte after the first is a continuation.
    while (!t.empty() && (static_cast<unsigned char>(t.back()) & 0xC0) == 0x80) t.pop_back();
    if (!t.empty()) t.pop_back();
  }
  return t;
}

// A number above zero of at most `most` bits, each length as likely.
Int of_bits(Rng& rng, std::uint64_t most) {
  const int128 top = int128{1} << rng.below(most);
  // 2^126 is the highest top, and twice it less one the greatest Int.
  return rng.between(Int::wide(top), Int::wide(top - 1 + top));
}

}  // namespace

std::span<const char32_t> mix() {
  return kMix;
}

std::uint64_t Draws::open() {
  // The most items, by how many collections and values of recursive types it is in; further in it is as the last.
  static constexpr std::array<std::uint64_t, 4> kMost = {40, 8, 3, 2};
  const auto deep = static_cast<std::size_t>(inside_ + kNested - left_);
  const std::uint64_t most = kMost.at(std::min(deep, kMost.size() - 1));
  ++inside_;
  return size(most);
}

std::uint64_t Draws::size(std::uint64_t most) {
  const auto way = rng.below(16);
  if (way < 2) return 0;
  if (way < 5) return 1;
  if (way < 8) return 2;
  if (way < 10) return std::min<std::uint64_t>(3, most);
  if (way < 13) return std::min(4 + rng.below(5), most);
  if (way == 13) return std::min(9 + rng.below(32), most);
  std::vector<std::uint64_t> sizes;
  for (const Int n : mentioned_.ints) {
    if (n >= Int{2} && n.value() <= static_cast<int128>(most)) sizes.push_back(static_cast<std::uint64_t>(n.value()));
  }
  if (sizes.empty()) return std::min(4 + rng.below(5), most);
  const auto near = sizes[rng.below(sizes.size())];
  return std::min(near + rng.below(3) - 1, most);
}

std::optional<Int> near(Rng& rng, const Known<Int>& known) {
  const std::optional<Int> n = known.one(rng);
  if (!n) return std::nullopt;
  int128 r = n->value();
  bool beyond = false;
  switch (rng.below(8)) {
    case 0:
      beyond = __builtin_sub_overflow(r, known.one(rng).value_or(Int{}).value(), &r);
      break;
    case 1:
      beyond = __builtin_mul_overflow(r, rng.between(2_i, 50_i).value(), &r);
      break;
    case 2:
    case 3:
    case 4:
      break;
    case 5:
      beyond = __builtin_sub_overflow(r, int128{1}, &r);
      break;
    default:
      beyond = __builtin_add_overflow(r, int128{1}, &r);
  }
  return beyond ? std::nullopt : std::optional{Int::wide(r)};
}

Int Draws::number() {
  const auto way = rng.below(16);
  if (way < 5) return rng.between(0_i, 10_i);
  if (way < 7) return rng.between(-10_i, -1_i);
  if (way == 7) return rng.between(11_i, 100_i);
  if (way < 10) return magnitude(rng);
  if (way == 10) {
    const Int power = Int::wide(int128{1} << kEdges.at(rng.below(kEdges.size())));
    const Int edge = power + rng.between(-1_i, 1_i);
    return rng.chance(1, 3) ? -edge : edge;
  }
  const std::optional<Int> n = near(rng, whole());
  return n ? *n : magnitude(rng);
}

Int magnitude(Rng& rng) {
  const Int n = of_bits(rng, 63);
  return rng.chance(1, 4) ? -n : n;
}

Int range(Rng& rng, Int lo, Int hi, const std::function<std::optional<Int>()>& beside) {
  const auto way = rng.below(16);
  std::optional<Int> n;
  if (way < 3) {
    // A range of one number has none beside it.
    const Int step = lo < hi ? 1_i : 0_i;
    n = std::array<Int, 4>{lo, hi, lo + step, hi - step}.at(rng.below(4));
  } else if (way < 7) {
    n = beside();
  } else if (way < 10) {
    const auto span = static_cast<uint128>(hi.value()) - static_cast<uint128>(lo.value());
    const auto high = static_cast<std::uint64_t>(span >> 64);
    const int bits = high != 0 ? 64 + std::bit_width(high) : std::bit_width(static_cast<std::uint64_t>(span));
    const int128 away = of_bits(rng, static_cast<std::uint64_t>(std::clamp(bits, 1, 126))).value();
    int128 r = 0;
    const bool beyond = hi <= 0_i ? __builtin_sub_overflow(hi.value(), away, &r)
                                  : __builtin_add_overflow(std::max(lo, 0_i).value(), away, &r);
    if (!beyond) n = Int::wide(r);
  }
  return n && lo <= *n && *n <= hi ? *n : rng.between(lo, hi);
}

Text Draws::word() {
  Text out;
  for (auto n = 1 + rng.below(8); n > 0; --n) out.push_back(kWord[rng.below(kWord.size())]);
  return out;
}

Text Draws::text() {
  Text out;
  const auto way = rng.below(16);
  if (way < 3) return word();
  if (way < 5) {
    for (auto n = rng.below(13); n > 0; --n) out.push_back(static_cast<char>(32 + rng.below(95)));
  } else if (way < 8) {
    for (auto n = rng.below(9); n > 0; --n) unicode::append(out, kMix.at(rng.below(kMix.size())));
  } else if (way == 8) {
    return out;
  } else if (way < 11) {
    const auto n = size(kLongest);
    const Text cycled = word();
    while (out.size() < n) out += cycled;
    out.resize(n);
  } else if (way < 14) {
    const bool mentioned = !rng.chance(1, 4) && !mentioned_.texts.empty();
    const Text between = mentioned ? mentioned_.texts[rng.below(mentioned_.texts.size())]
                                   : Text{kSeparators.at(rng.below(kSeparators.size()))};
    const auto pieces = 1 + rng.below(4);
    for (std::uint64_t i = 0; i < pieces; ++i) {
      if (i > 0) out += between;
      if (!rng.chance(1, 3)) out += word();
    }
    return pieces == 1 ? between : out;
  } else {
    const std::vector<Text>& texts = there_->texts.empty() ? drawn_->texts : there_->texts;
    return texts.empty() ? word() : like(rng, texts[rng.below(texts.size())]);
  }
  return out;
}

std::optional<Text> Draws::known_text(const std::function<bool(const Text&)>& fits) {
  const auto way = rng.below(16);
  if (way >= 5) return std::nullopt;
  std::vector<Text> known;
  std::ranges::copy_if((way < 3 ? mentioned_ : way == 3 ? *there_ : *drawn_).texts, std::back_inserter(known), fits);
  if (known.empty()) return std::nullopt;
  return known[rng.below(known.size())];
}

std::uint64_t Draws::fitted(std::uint64_t has, std::uint64_t lo, std::uint64_t hi) {
  hi = std::min(hi, std::max(lo, kLongest));
  const auto way = rng.below(8);
  return way == 0 ? lo : way == 1 ? hi : std::clamp(has, lo, hi);
}

Text Draws::sized(const Text& text, std::uint64_t lo, std::uint64_t hi) {
  const auto has = static_cast<std::uint64_t>(rt::size(text).value());
  const auto n = fitted(has, lo, hi);
  if (n <= has) return rt::take(text, Int{n});
  Text more;
  const Text cycled = word();
  while (more.size() < n - has) more += cycled;
  more.resize(n - has);
  return text + more;
}

}  // namespace rt::test
