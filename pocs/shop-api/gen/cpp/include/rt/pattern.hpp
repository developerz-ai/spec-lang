// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `Regex`: patterns over text, compiled to tables when the program was. The answer is the same in every language the
// program is printed in, and a text is read once.
#ifndef RT_PATTERN_HPP
#define RT_PATTERN_HPP

#include <cstdint>
#include <optional>
#include <span>
#include <string_view>

#include "rt/value.hpp"

namespace rt {

// The code points `first..=last`, which every pattern step treats alike.
struct CharClass {
  char32_t first;
  char32_t last;
  std::uint16_t number;
};

// A pattern as it is written, and a deterministic automaton over code points that starts in state 0.
struct Pattern {
  std::string_view text;
  // Ascending; a code point outside all of them is no match.
  std::span<const CharClass> classes;
  // The next state: a row per state, a column per class number.
  std::span<const std::uint16_t> next;
  // Whether a text may end here, by state.
  std::span<const bool> accept;
};

// The class of a code point; none where it is in no match.
std::optional<std::uint16_t> class_of(const Pattern& pattern, char32_t c);

// One of the program's patterns: equal and ordered as their texts are.
class Regex {
 public:
  constexpr explicit Regex(const Pattern& pattern) : pattern_(&pattern) {}
  // Whether the whole of the text is one of the pattern's.
  bool matches(std::string_view text) const;

  friend constexpr std::strong_ordering operator<=>(Regex a, Regex b) {
    return a.pattern_->text <=> b.pattern_->text;
  }
  friend constexpr bool operator==(Regex a, Regex b) {
    return a.pattern_->text == b.pattern_->text;
  }
  // `re"a+"`, as it is written.
  friend Text show(Regex regex) {
    return "re\"" + Text{regex.pattern_->text} + "\"";
  }

 private:
  const Pattern* pattern_;
};

}  // namespace rt

#endif  // RT_PATTERN_HPP
