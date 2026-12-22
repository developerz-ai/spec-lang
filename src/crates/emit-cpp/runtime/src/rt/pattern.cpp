#include "rt/pattern.hpp"

#include <algorithm>

#include "rt/text.hpp"

namespace rt {

bool Regex::matches(std::string_view text) const {
  const auto& [_, classes, next, accept] = *pattern_;
  const std::size_t columns = next.size() / accept.size();
  std::size_t state = 0;
  for (std::size_t at = 0; at < text.size();) {
    const char32_t c = unicode::next(text, at);
    const auto of_c = std::ranges::lower_bound(classes, c, {}, &CharClass::last);
    if (of_c == classes.end() || of_c->first > c) return false;
    state = next[state * columns + of_c->number];
  }
  return accept[state];
}

}  // namespace rt
