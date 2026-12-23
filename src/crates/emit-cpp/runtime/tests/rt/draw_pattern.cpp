#include "rt/draw_pattern.hpp"

#include <algorithm>

#include "rt/text.hpp"

namespace rt::test {

Walk::Walk(const Pattern& table, std::uint64_t least, std::optional<std::uint64_t> most)
    : table_(table),
      least_(least),
      most_(most),
      classes_(table.next.size() / table.accept.size()),
      ends_{{table.accept.begin(), table.accept.end()}} {
  for (const CharClass& range : table.classes) classes_.at(range.number).ranges.emplace_back(range.first, range.last);
  const auto put = [&](char32_t c, std::vector<char32_t> Characters::* to) {
    if (const auto found = class_of(table_, c)) (classes_.at(*found).*to).push_back(c);
  };
  for (char32_t c = U' '; c <= U'~'; ++c) put(c, &Characters::plain);
  for (const char32_t c : mix()) put(c, &Characters::mix);
}

bool Walk::takes(const Text& text) const {
  const auto size = static_cast<std::uint64_t>(rt::size(text).value());
  return least_ <= size && size <= most_.value_or(size) && Regex{table_}.matches(text);
}

std::uint64_t Walk::size(Draws& g) {
  const std::uint64_t capped = std::max(kLongest, least_);
  const std::uint64_t top = std::min(most_.value_or(capped), capped);
  const auto way = g.rng.below(8);
  if (way == 0) return least_;
  if (way == 1 && most_) return top;
  const std::uint64_t n = g.size(top);
  return n < least_ ? std::min(least_ + n, top) : n;
}

Text Walk::draw(Draws& g) {
  if (std::optional<Text> known = g.known_text([&](const Text& text) { return takes(text); })) return *std::move(known);
  std::uint64_t left = size(g);
  while (left > least_ && !can_end(left, 0)) --left;
  const bool plain = g.rng.chance(1, 2);
  Text text;
  for (std::size_t state = 0; left > 0; --left) {
    std::vector<std::size_t> ways;
    for (std::size_t way = 0; way < classes_.size(); ++way) {
      if (can_end(left - 1, next(state, way))) ways.push_back(way);
    }
    const std::size_t way = ways.at(g.rng.below(ways.size()));
    unicode::append(text, character(g.rng, classes_.at(way), plain));
    state = next(state, way);
  }
  return text;
}

bool Walk::can_end(std::uint64_t left, std::size_t state) {
  while (ends_.size() <= left) {
    const std::vector<bool>& last = ends_.back();
    std::vector<bool> row(last.size());
    for (std::size_t from = 0; from < row.size(); ++from) {
      for (std::size_t way = 0; way < classes_.size() && !row[from]; ++way) row[from] = last[next(from, way)];
    }
    if (row == last) break;
    ends_.push_back(std::move(row));
  }
  return ends_[std::min<std::uint64_t>(left, ends_.size() - 1)][state];
}

char32_t Walk::character(Rng& rng, const Characters& of, bool plain) {
  const auto way = plain ? 3 : rng.below(4);
  if (way == 3 && !of.plain.empty()) return of.plain[rng.below(of.plain.size())];
  if (way == 2 && !of.mix.empty()) return of.mix[rng.below(of.mix.size())];
  const auto [first, last] = of.ranges.at(rng.below(of.ranges.size()));
  if (way == 0) return rng.chance(1, 2) ? first : last;
  return first + static_cast<char32_t>(rng.below(last - first + 1));
}

}  // namespace rt::test
