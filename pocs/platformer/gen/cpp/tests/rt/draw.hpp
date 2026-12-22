// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What the draws of a check lean on, and the values of the types every program has: the generator of `spec-lang test`,
// step for step, so a property or a law here draws the engine's inputs (src/crates/lir/README.md of spec-lang,
// Generation).
#pragma once

#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <utility>
#include <vector>

#include "rt/random.hpp"
#include "rt/value.hpp"

namespace rt::test {

// How many values of one type may be tried before its claim counts as unmet.
inline constexpr int kTries = 400;
// How many values of recursive types are drawn one inside the other; the next has none in it.
inline constexpr int kNested = 5;

// Whole numbers and texts.
struct Plain {
  std::vector<Int> ints;
  std::vector<Text> texts;
};

// Values by the type they stand at, in the order they were seen: `ints` those at `Int` or a range, `texts` those at
// `Text`, `of` those of each type of which a value may be drawn again.
template <class Typed>
struct Seen : Plain {
  Typed of;
};

// What a check and all it reaches is written with; `consts` shows every value that stands in the constants.
template <class Typed>
struct Mentions : Plain {
  std::function<void(Seen<Typed>&)> consts = {};
};

// The draws that do not depend on the program's types. A copy goes with every value drawn inside another: how deep it
// is ends with it.
class Draws {
 public:
  Draws(Rng& numbers, const Plain& mentioned, const Plain& there, const Plain& drawn)
      : rng(numbers), mentioned_(mentioned), there_(there), drawn_(drawn) {}

  Rng& rng;

  // A small number, one of any magnitude, one where a machine word breaks, one near a known one.
  Int number();
  // A number of lo..=hi: an end, one beside an end, one near a known one, one of any distance from the end closest to
  // zero, or any.
  Int range(Int lo, Int hi);
  // A word, printable ASCII, a mix, nothing, one of a length the program mentions, one it mentions, alone or between
  // words, or one near a known one.
  Text text();

  // Goes into a collection and gives how many items it has; `close` leaves it.
  std::uint64_t open();
  void close() {
    --inside_;
  }
  // Goes into a value of a recursive type.
  void enter() {
    left_ = left_ > 0 ? left_ - 1 : 0;
  }
  // Inside no value of a recursive type.
  bool outside() const {
    return left_ == kNested;
  }
  // What may end here has to.
  bool ended() const {
    return left_ == 0;
  }
  // Whether a state of a start world stays as it is in the initial one.
  bool keeps() {
    return rng.chance(1, 2);
  }
  // Which of the `count` fields of a record that is there already is drawn anew, or -1: it stays as it is.
  int other_field(int count) {
    return count == 0 || rng.chance(1, 2) ? -1 : static_cast<int>(rng.below(static_cast<std::uint64_t>(count)));
  }

 private:
  std::uint64_t size(std::uint64_t most);
  // A number the program mentions, one of the world, or one drawn a moment ago.
  std::optional<Int> known();
  // A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance.
  std::optional<Int> near();
  Int magnitude();
  // A number above zero of at most `most` bits, each length as likely.
  Int of_bits(std::uint64_t most);
  Text word();

  const Plain& mentioned_;
  const Plain& there_;
  const Plain& drawn_;
  int left_ = kNested;
  int inside_ = 0;
};

// The draws of one call, one start world, one run or one set of a law's parameters.
template <class Typed>
struct Gen : Draws {
  Gen(Rng& numbers, const Mentions<Typed>& mentioned, const Seen<Typed>& in_reach, Seen<Typed>& so_far)
      : Draws(numbers, mentioned, in_reach, so_far), mentions(mentioned), there(in_reach), drawn(so_far) {}

  const Mentions<Typed>& mentions;
  // The values in reach.
  const Seen<Typed>& there;
  // What was drawn so far.
  Seen<Typed>& drawn;

  template <class T>
  std::optional<T> one_of(const std::vector<T>& values) {
    if (values.empty()) return std::nullopt;
    return values[rng.below(values.size())];
  }

  // A value that is there already: in the world, drawn a moment ago, or a constant.
  template <class T>
  std::optional<T> again(std::vector<T> Typed::* of) {
    const auto way = rng.below(8);
    if (way > 4) return std::nullopt;
    if (way == 4) {
      Seen<Typed> seen;
      if (mentions.consts) mentions.consts(seen);
      return one_of(seen.of.*of);
    }
    if (way < 3 && !(there.of.*of).empty()) return one_of(there.of.*of);
    const std::vector<T>& before = drawn.of.*of;
    if (way < 2 || before.empty()) return std::nullopt;
    return rng.chance(1, 2) ? before.back() : one_of(before);
  }
};

// A value kept when it conforms.
template <class T, class Fresh, class Ok>
T keep(Fresh&& fresh, Ok&& conforms, const char* type) {
  for (int i = 0; i < kTries; ++i) {
    T value = fresh();
    if (conforms(value)) return value;
  }
  stop("E-GEN", Text{"no value of `"} + type + "` found in 400 tries");
}

// The same of a type of which a value may be drawn again: where `may_take`, one that is there already, `change`d, or
// else a fresh one.
template <class T, class Typed, class Fresh, class Change, class Ok>
T keep_or_take(Gen<Typed>& g, std::vector<T> Typed::* of, bool may_take, Fresh&& fresh, Change&& change, Ok&& conforms,
               const char* type) {
  T value = keep<T>(
      [&]() -> T {
        std::optional<T> taken = may_take ? g.again(of) : std::nullopt;
        if (!taken) return fresh();
        change(*taken);
        return std::move(*taken);
      },
      conforms, type);
  (g.drawn.of.*of).push_back(value);
  return value;
}

template <class T, class F>
List<T> draw_list(Draws& g, F&& item) {
  List<T> out;
  for (auto n = g.open(); n > 0; --n) out.push_back(item());
  g.close();
  return out;
}
template <class T, class F>
Set<T> draw_set(Draws& g, F&& item) {
  Set<T> out;
  for (auto n = g.open(); n > 0; --n) out.insert(item());
  g.close();
  return out;
}
template <class K, class V, class F, class G>
Map<K, V> draw_map(Draws& g, F&& key, G&& value) {
  Map<K, V> out;
  for (auto n = g.open(); n > 0; --n) {
    K k = key();
    out.insert_or_assign(std::move(k), value());
  }
  g.close();
  return out;
}

}  // namespace rt::test
