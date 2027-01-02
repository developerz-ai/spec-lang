// A law over two traces: a run, and one beside it. The second begins in the same world and is the first with a few of its
// choices left out, changed, or others added between them, drawn as the engine draws them.
#ifndef RT_PAIR_HPP
#define RT_PAIR_HPP

#include <cstddef>
#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "rt/random.hpp"
#include "rt/suite.hpp"

namespace rt::test {

// How often the second run goes its own way, at most.
inline constexpr std::uint64_t kEdits = 4;
// How many identities one choice can make here.
inline constexpr std::uint64_t kIds = std::uint64_t{1} << 20;

// What the second run does where the first makes a choice, and behind the last.
struct Turn {
  // How many choices of its own it makes first.
  std::uint64_t own = 0;
  // It does not make that of the first.
  bool without = false;
  // It makes it with another argument.
  bool changed = false;
};

inline std::vector<Turn> turns(Rng& rng, std::size_t choices) {
  std::vector<Turn> found(choices + 1);
  for (std::uint64_t edits = rng.below(kEdits) + 1; edits > 0; --edits) {
    const auto at = static_cast<std::size_t>(rng.below(choices + 1));
    const std::uint64_t how = rng.below(4);
    if (how == 3 || at == choices) {
      ++found[at].own;
    } else if (how < 2) {
      found[at].without = true;
    } else {
      found[at].changed = true;
    }
  }
  return found;
}

// The suite of a program with a law over two traces, on top of the one that its other laws have.
template <class Base>
class PairSuite : public Base {
 public:
  using Machine = typename Base::MachineT;
  using World = typename Base::WorldT;
  using Base::Base;

  // The laws over two traces, by their numbers.
  std::set<std::size_t> pairs;

 protected:
  using LawDef = typename Base::LawDef;
  using Runs = typename Base::Runs;
  using Walk = typename Base::Walk;

  Runs runs(Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) override {
    if (!pairs.contains(law)) return Base::runs(rng, law, i, start);
    const LawDef& def = this->laws[law];
    // A handler cannot be copied, so the second machine is led to the start by the same calls.
    Rng same = rng;
    Side one;
    this->to_start(one.machine, rng, law, i, start);
    one.walk.reach(one.machine.world, Base::when(one.machine));
    Chances chances{seed_for(this->config_.seed, def.name + "#world", i), made(one.machine) / kIds + 1, {}};
    std::vector<Made> first;
    {
      std::optional<Close> close = Close::draw(rng, def.traced, def.things, i);
      const auto watched = this->watching(one.machine, one.walk, law);
      for (std::uint64_t step = 0; step < this->config_.steps && !one.walk.stopped; ++step) {
        if (one.walk.steps.size() >= kLong) break;
        std::optional<Choice> choice = drawn(one, rng, law, close ? &*close : nullptr);
        if (!choice) break;
        choice->order = rng.state();
        if (make(one, chances, *choice, rng)) first.push_back({*std::move(choice), one.walk.steps.size()});
      }
    }
    Side two;
    this->to_start(two.machine, same, law, i, start);
    two.walk.reach(two.machine.world, Base::when(two.machine));
    const auto watched = this->watching(two.machine, two.walk, law);
    auto ends = beside(first, two, chances, rng, law);
    return Runs{std::move(one.walk), std::move(two.walk), std::move(ends)};
  }

 private:
  // One of the two, and how often each choice was made in it: a call as it is shown, any other by its order.
  struct Side {
    Machine machine;
    Walk walk;
    std::map<std::string, std::uint64_t> likes;
  };
  // A choice of the first that was possible, and how many steps there were after it.
  struct Made {
    Choice choice;
    std::size_t steps;
  };
  // The chance of the two. A call draws from a row of its own, which is given by the call and by how many like it came
  // before: so what one caller is answered does not hang on what the others did.
  struct Chances {
    std::uint64_t seed;
    // The number of the first choice; the identities of a choice are counted from its number.
    std::uint64_t from;
    // The number of each choice of either run, in the order they were made, those of the first run first.
    std::map<std::pair<std::string, std::uint64_t>, std::uint64_t> numbers;
  };

  // What happens next on one side; empty when nothing can, or when drawing it stopped the run.
  std::optional<Choice> drawn(Side& side, Rng& rng, std::size_t law, Close* close) {
    try {
      return this->next(side.machine, rng, law, close);
    } catch (...) {
      side.walk.stopped = current_diag();
      return std::nullopt;
    }
  }

  // Makes the second run beside the choices of the first, and says how many steps the two have wherever the law is asked:
  // at the start, then after each turn.
  std::vector<std::pair<std::size_t, std::size_t>> beside(const std::vector<Made>& first, Side& two, Chances& chances,
                                                          Rng& rng, std::size_t law) {
    std::vector<std::pair<std::size_t, std::size_t>> ends{{0, 0}};
    const auto turn = [&](std::size_t done, const std::optional<Choice>& choice) {
      if (choice) {
        Rng orders{choice->order};
        make(two, chances, *choice, orders);
      }
      ends.emplace_back(done, two.walk.steps.size());
    };
    std::size_t done = 0;
    const std::vector<Turn> all = turns(rng, first.size());
    for (std::size_t at = 0; at < all.size(); ++at) {
      for (std::uint64_t own = all[at].own; own > 0; --own) {
        std::optional<Choice> choice = drawn(two, rng, law, nullptr);
        if (two.walk.stopped) return ends;
        if (!choice) continue;
        choice->order = rng.next();
        turn(done, choice);
        if (two.walk.stopped) return ends;
      }
      if (at == first.size()) break;
      std::optional<Choice> choice;
      if (!all[at].without) choice = first[at].choice;
      if (choice && all[at].changed) choice = changed(*choice, two, rng, this->laws[law]);
      done = first[at].steps;
      turn(done, choice);
      if (two.walk.stopped) break;
    }
    return ends;
  }

  // The call with one of its arguments taken from another call of its rule, drawn where the second run is; empty when it
  // has none, and for what is no call.
  std::optional<Choice> changed(Choice choice, Side& two, Rng& rng, const LawDef& def) {
    Event& event = choice.event;
    if (choice.kind != Choice::Kind::call || event.args.empty()) return std::nullopt;
    const auto other = this->random_event(two.machine, rng, def, {event.rule});
    if (!other) return std::nullopt;
    const auto at = static_cast<std::size_t>(rng.below(event.args.size()));
    event.args[at] = other->args.at(at);
    return choice;
  }

  // The next choice of a run. False when it was not possible there, or stopped it.
  bool make(Side& side, Chances& chances, const Choice& choice, Rng& rng) {
    const bool is_call = choice.kind == Choice::Kind::call;
    const std::string what = is_call ? show(choice.event) : std::to_string(choice.order);
    const std::uint64_t like = side.likes[what]++;
    const std::uint64_t next = chances.from + chances.numbers.size();
    const std::uint64_t ids = chances.numbers.try_emplace({what, like}, next).first->second * kIds;
    chance_from(side.machine, is_call ? seed_for(chances.seed, what, like) : choice.order, ids);
    try {
      const bool done = this->does(side.machine, side.walk, choice, rng);
      if (made(side.machine) > ids + kIds) {
        stop("E-RUNTIME",
             "one call took more than " + std::to_string(kIds) + " fresh ids, where two runs are compared");
      }
      return done;
    } catch (...) {
      side.walk.stopped = current_diag();
      return false;
    }
  }

  // What is drawn from here on begins at `seed`, and identities are counted from `ids`. Only a machine with counters draws
  // or makes any.
  static void chance_from([[maybe_unused]] Machine& machine, [[maybe_unused]] std::uint64_t seed,
                          [[maybe_unused]] std::uint64_t ids) {
    if constexpr (requires { machine.counters(); }) {
      auto numbers = machine.counters();
      numbers.words = Int{seed};
      numbers.ids = Int{ids};
      machine.set_counters(numbers);
    }
  }

  // How many identities the machine has made.
  static std::uint64_t made([[maybe_unused]] const Machine& machine) {
    if constexpr (requires { machine.counters(); }) {
      return static_cast<std::uint64_t>(machine.counters().ids.value());
    } else {
      return 0;
    }
  }
};

}  // namespace rt::test

#endif  // RT_PAIR_HPP
