// What a trace hands to a parameter `own T`: a value of the ledger of `T`, which somebody owns, never one that was made
// up.
#ifndef RT_OWNED_HPP
#define RT_OWNED_HPP

#include <algorithm>
#include <cstddef>
#include <utility>

#include "rt/random.hpp"
#include "rt/value.hpp"

namespace rt::test {

// The values of a ledger that a call has not taken yet.
template <class T>
class Left {
 public:
  explicit Left(const List<T>& ledger) : owned_(ledger) {}

  // One of them; a rule that wants more than there are is not called.
  T draw(Rng& rng) {
    const auto at = owned_.begin() + static_cast<std::ptrdiff_t>(rng.below(owned_.size()));
    T value = std::move(*at);
    owned_.erase(at);
    return value;
  }
  // This one, if it is there.
  bool take(const T& value) {
    const auto at = std::ranges::find(owned_, value);
    if (at == owned_.end()) return false;
    owned_.erase(at);
    return true;
  }

 private:
  List<T> owned_;
};

}  // namespace rt::test

#endif  // RT_OWNED_HPP
