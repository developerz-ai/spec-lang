// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// A close trace: some of the rules, about a few of the things that the world holds, near the moments that this one keeps.
// What a program does wrong shows mostly in several calls about the same thing, and calls drawn from all there is seldom
// meet. Some of the rules, since other mistakes show only where nobody does one of them.
#ifndef RT_CLOSE_HPP
#define RT_CLOSE_HPP

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <vector>

#include "rt/random.hpp"
#include "rt/value.hpp"

namespace rt::test {

class Close {
 public:
  // The things of a kind that key a state of the world, a state after the other.
  using Keys = std::function<std::vector<Dyn>(int)>;

  // Of trace `i` of a law that calls these rules and is about these kinds of things; empty where that is as any other.
  static std::optional<Close> draw(Rng& rng, const std::vector<int>& rules, const std::vector<int>& kinds,
                                   std::uint64_t i) {
    if (i % 4 < 2) return std::nullopt;
    Close close;
    for (const int rule : rules) {
      if (rng.chance(1, 2)) close.rules_.push_back(rule);
    }
    if (close.rules_.empty()) close.rules_ = rules;
    for (const int kind : kinds) close.things_.push_back({kind, static_cast<std::size_t>(rng.below(3)) + 1, {}});
    return close;
  }

  // The rules it calls.
  const std::vector<int>& rules() const {
    return rules_;
  }

  // While it knows fewer things of a kind than it may, one more of those that are there joins them.
  void looks(Rng& rng, const Keys& keys) {
    for (Few& few : things_) {
      while (few.known.size() < few.most) {
        std::vector<Dyn> others;
        for (const Dyn& key : keys(few.kind)) {
          if (!has(few.known, key) && !has(others, key)) others.push_back(key);
        }
        if (others.empty()) break;
        few.known.push_back(others[rng.below(others.size())]);
      }
    }
  }

  // What an argument of this kind is about; empty where it is drawn as in any trace.
  std::optional<Dyn> about(Rng& rng, int kind) const {
    const auto few = std::ranges::find(things_, kind, &Few::kind);
    if (few == things_.end() || few->known.empty()) return std::nullopt;
    if (few->known.size() < few->most && !rng.chance(1, 2)) return std::nullopt;
    return few->known[rng.below(few->known.size())];
  }

 private:
  // The things of one kind that it knows, and how many it may.
  struct Few {
    int kind;
    std::size_t most;
    std::vector<Dyn> known;
  };

  static bool has(const std::vector<Dyn>& values, const Dyn& value) {
    return std::ranges::find(values, value) != values.end();
  }

  std::vector<int> rules_;
  std::vector<Few> things_;
};

}  // namespace rt::test

#endif  // RT_CLOSE_HPP
