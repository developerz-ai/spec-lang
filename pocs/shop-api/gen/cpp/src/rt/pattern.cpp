// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/pattern.hpp"

#include <algorithm>

#include "rt/text.hpp"

namespace rt {

std::optional<std::uint16_t> class_of(const Pattern& pattern, char32_t c) {
  const auto found = std::ranges::lower_bound(pattern.classes, c, {}, &CharClass::last);
  if (found == pattern.classes.end() || found->first > c) return std::nullopt;
  return found->number;
}

bool Regex::matches(std::string_view text) const {
  const auto& next = pattern_->next;
  const auto& accept = pattern_->accept;
  const std::size_t columns = next.size() / accept.size();
  std::size_t state = 0;
  for (std::size_t at = 0; at < text.size();) {
    const auto found = class_of(*pattern_, unicode::next(text, at));
    if (!found) return false;
    state = next[state * columns + *found];
  }
  return accept[state];
}

}  // namespace rt
