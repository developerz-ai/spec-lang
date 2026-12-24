// The draws of texts that a pattern leaves: a walk along its table that takes only what can still end, so no draw is
// thrown away.
#ifndef RT_DRAW_PATTERN_HPP
#define RT_DRAW_PATTERN_HPP

#include <cstdint>
#include <optional>
#include <utility>
#include <vector>

#include "rt/draw.hpp"
#include "rt/pattern.hpp"

namespace rt::test {

class Walk {
 public:
  // What the pattern and the size of a type leave of all texts. `least` is the size of the shortest; no text has a
  // greater one than `most`, or without it there is always a longer one.
  Walk(const Pattern& table, std::uint64_t least, std::optional<std::uint64_t> most);

  // One that is known, else one made along the table.
  Text draw(Draws& g);

 private:
  // The characters of a class.
  struct Characters {
    std::vector<std::pair<char32_t, char32_t>> ranges;
    std::vector<char32_t> plain;
    std::vector<char32_t> mix;
  };

  bool takes(const Text& text) const;
  std::uint64_t size(Draws& g);
  std::uint16_t next(std::size_t state, std::size_t of_class) const {
    return table_.next[state * classes_.size() + of_class];
  }
  // Whether a text can end after exactly `left` more characters from this state.
  bool can_end(std::uint64_t left, std::size_t state);
  static char32_t character(Rng& rng, const Characters& of, bool plain);

  Pattern table_;
  std::uint64_t least_;
  std::optional<std::uint64_t> most_;
  std::vector<Characters> classes_;
  // By how many characters are left, whether a text can end after exactly as many, by state. All behind the last row are
  // like it.
  std::vector<std::vector<bool>> ends_;
};

}  // namespace rt::test

#endif  // RT_DRAW_PATTERN_HPP
