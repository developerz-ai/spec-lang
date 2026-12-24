// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What the draws of a check lean on, and the values of the types every program has: the generator of `spec-lang test`,
// step for step, so a property or a law here draws the engine's inputs (src/crates/lir/README.md of spec-lang,
// Generation).
#ifndef RT_DRAW_HPP
#define RT_DRAW_HPP

#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <span>
#include <utility>
#include <vector>

#include "rt/close.hpp"
#include "rt/random.hpp"
#include "rt/value.hpp"

namespace rt::test {

// How many values of one type may be tried before its claim counts as unmet.
inline constexpr int kTries = 400;
// How many values of recursive types are drawn one inside the other; the next has none in it.
inline constexpr int kNested = 5;

// The most characters of a text drawn for its length.
inline constexpr std::uint64_t kLongest = 1000;

// Unicode space, controls, astral characters, letters that change size or shape in another case, marks that join the
// letter before them, and what a shell or a string literal reads as its own.
std::span<const char32_t> mix();

// Whole numbers and texts.
struct Plain {
  std::vector<Int> ints;
  std::vector<Text> texts;
};

// Whether a place with the labels `under` has all of `labels`: 1 is `@pii`, 2 `@secret`, 3 both.
constexpr bool is_within(unsigned labels, unsigned under) {
  return (labels | under) == under;
}

// Values by the type they stand at, in the order they were seen: `ints` those at `Int` or a range, `texts` those at
// `Text`, `of` those of each type of which a value may be drawn again. A value under a label is among them only for a
// place that is under it too.
template <class Typed>
struct Seen : Plain {
  Typed of;
  // The labels of the place they are for.
  unsigned under = 0;

  bool knows(unsigned labels) const {
    return is_within(labels, under);
  }
};

// What is there for a place under each set of labels, each at its number. `Typed::kSets` is 1 where nothing has a label.
template <class Typed>
class Sights {
 public:
  Sights() {
    for (unsigned under = 0; under < sets_.size(); ++under) sets_.at(under).under = under;
  }

  const Seen<Typed>& from(unsigned labels) const {
    return sets_.at(labels);
  }

  // Has `show` put what it knows into each.
  template <class Show>
  void see(Show&& show) {
    for (Seen<Typed>& seen : sets_) show(seen);
  }

  // Has `put` add a value of a place with these labels.
  template <class Put>
  void keep(unsigned labels, Put&& put) {
    for (Seen<Typed>& seen : sets_) {
      if (seen.knows(labels)) put(seen);
    }
  }

 private:
  std::array<Seen<Typed>, Typed::kSets> sets_;
};

// What a check and all it reaches is written with; `consts` shows every value that stands in the constants.
template <class Typed>
struct Mentions : Plain {
  std::function<void(Seen<Typed>&)> consts = {};
  // Only the numbers that are no Int, and the addresses.
  Typed of = {};
};

// The numbers of one kind. Those of one kind lean on each other, two kinds never.
template <class N>
struct Known {
  const std::vector<N>& mentioned;
  const std::vector<N>& there;
  const std::vector<N>& drawn;

  // One the program mentions, one of the world, or one drawn a moment ago.
  std::optional<N> one(Rng& rng) const {
    const std::array<const std::vector<N>*, 3> from = {&mentioned, &there, &drawn};
    const auto way = rng.below(4);
    const std::size_t first = way == 0 ? 0 : way - 1;
    for (std::size_t i = 0; i < from.size(); ++i) {
      const std::vector<N>& numbers = *from.at((first + i) % from.size());
      if (!numbers.empty()) return numbers[rng.below(numbers.size())];
    }
    return std::nullopt;
  }
};

// A number a program may treat in a way of its own: one that is known, one beside it, a multiple, a distance.
std::optional<Int> near(Rng& rng, const Known<Int>& known);
// A number of lo..=hi: an end, one beside an end, one `beside` a known one, one of any distance from the end closest to
// zero, or any.
Int range(Rng& rng, Int lo, Int hi, const std::function<std::optional<Int>()>& beside);
// Of a length in bits drawn first; one in four is negative.
Int magnitude(Rng& rng);

// The draws that do not depend on the program's types. A copy goes with every value drawn inside another: how deep it
// is ends with it.
class Draws {
 public:
  Draws(Rng& numbers, const Plain& mentioned, const Plain& there, const Plain& drawn)
      : rng(numbers), mentioned_(mentioned), there_(&there), drawn_(&drawn) {}

  Rng& rng;

  // A small number, one of any magnitude, one where a machine word breaks, one near a known one.
  Int number();
  // A number of lo..=hi.
  Int range(Int lo, Int hi) {
    return test::range(rng, lo, hi, [&] { return near(rng, whole()); });
  }
  // A word, printable ASCII, a mix, nothing, one of a length the program mentions, one it mentions, alone or between
  // words, or one near a known one.
  Text text();
  // The text with a size in lo..=hi: the least or the most now and then, else its own or the end closest to that. It is
  // cut, or goes on with a word over and over. Of kLongest at most, unless the least is more.
  Text sized(const Text& text, std::uint64_t lo, std::uint64_t hi);
  // What a size of `has` becomes in lo..=hi, as `sized` says.
  std::uint64_t fitted(std::uint64_t has, std::uint64_t lo, std::uint64_t hi);

  // How many characters or items; few most of the time, sometimes near a number the program mentions; at most `most`.
  std::uint64_t size(std::uint64_t most);
  // Now and then a text the program mentions, one of the world or one drawn a moment ago, of those that fit.
  std::optional<Text> known_text(const std::function<bool(const Text&)>& fits);

  // Goes into a collection and gives how many items it has; `close` leaves it.
  std::uint64_t open();
  // Goes into one whose size is known; `close` leaves it too.
  void enclose() {
    ++inside_;
  }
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

 protected:
  void lean_on(const Plain& there, const Plain& drawn) {
    there_ = &there;
    drawn_ = &drawn;
  }

 private:
  Known<Int> whole() const {
    return {mentioned_.ints, there_->ints, drawn_->ints};
  }
  Text word();

  const Plain& mentioned_;
  const Plain* there_;
  const Plain* drawn_;
  int left_ = kNested;
  int inside_ = 0;
};

// The draws of one call, one start world, one run or one set of a law's parameters.
template <class Typed>
struct Gen : Draws {
  // `in_reach` are the values there are, `so_far` those drawn.
  Gen(Rng& numbers, const Mentions<Typed>& mentioned, const Sights<Typed>& in_reach, Sights<Typed>& so_far)
      : Draws(numbers, mentioned, in_reach.from(0), so_far.from(0)),
        mentions(mentioned),
        in_reach_(in_reach),
        so_far_(so_far) {}

  const Mentions<Typed>& mentions;
  // What the call of a close trace is about, and what keys the states; null in any other.
  Close* close = nullptr;
  Close::Keys keys = {};

  // What there is to know is known before the first argument that nobody owns is drawn.
  void looks() {
    if (close != nullptr) close->looks(rng, keys);
  }
  // An argument that is one of the things of this kind, else as `drawn` draws it.
  template <class Drawn>
  Dyn about(int kind, Drawn&& drawn) {
    if (close == nullptr) return drawn();
    const std::optional<Dyn> one = close->about(rng, kind);
    return one ? *one : drawn();
  }

  // The draws of a place with these labels beside those around it.
  Gen under(unsigned labels) const {
    Gen inside = *this;
    inside.labels_ |= labels;
    inside.lean_on(inside.there(), inside.drawn());
    return inside;
  }

  // Has `put` add the value of this place to those drawn.
  template <class Put>
  void keep(Put&& put) {
    so_far_.keep(labels_, put);
  }

  // The numbers of a kind that few programs have.
  template <class N>
  Known<N> known(std::vector<N> Typed::* of) const {
    return {mentions.of.*of, there().of.*of, drawn().of.*of};
  }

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
      seen.under = labels_;
      if (mentions.consts) mentions.consts(seen);
      return one_of(seen.of.*of);
    }
    if (way < 3 && !(there().of.*of).empty()) return one_of(there().of.*of);
    const std::vector<T>& before = drawn().of.*of;
    if (way < 2 || before.empty()) return std::nullopt;
    return rng.chance(1, 2) ? before.back() : one_of(before);
  }

 private:
  const Seen<Typed>& there() const {
    return in_reach_.from(labels_);
  }
  const Seen<Typed>& drawn() const {
    return so_far_.from(labels_);
  }

  const Sights<Typed>& in_reach_;
  Sights<Typed>& so_far_;
  unsigned labels_ = 0;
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
  T value = keep<T>([&]() -> T {
    std::optional<T> taken = may_take ? g.again(of) : std::nullopt;
    if (!taken) return fresh();
    change(*taken);
    return std::move(*taken);
  }, conforms, type);
  g.keep([&](Seen<Typed>& seen) { (seen.of.*of).push_back(value); });
  return value;
}

template <class T, class F>
List<T> draw_list(Draws& g, F&& item) {
  List<T> out;
  for (auto n = g.open(); n > 0; --n) out.push_back(item());
  g.close();
  return out;
}
// An `Array[T, n]`: every item, for it has no size to draw.
template <class A, class F>
A draw_array(F&& item) {
  A out{};
  for (auto& x : out) x = item();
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

#endif  // RT_DRAW_HPP
