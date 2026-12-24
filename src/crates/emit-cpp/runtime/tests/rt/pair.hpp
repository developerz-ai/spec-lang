// A law over two traces: a run, and one beside it. The second begins in the same world and is the first with a few of its
// calls left out, changed, or others added between them, drawn as the engine draws them. In neither does anything happen
// but calls.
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
// How many identities one call can make here.
inline constexpr std::uint64_t kIds = std::uint64_t{1} << 20;

// What the second run does where the first makes a call, and behind the last.
struct Turn {
  // How many calls of its own it makes first.
  std::uint64_t own = 0;
  // It does not make the call of the first.
  bool without = false;
  // It makes it with another argument.
  bool changed = false;
};

inline std::vector<Turn> turns(Rng& rng, std::size_t calls) {
  std::vector<Turn> found(calls + 1);
  for (std::uint64_t edits = rng.below(kEdits) + 1; edits > 0; --edits) {
    const auto at = static_cast<std::size_t>(rng.below(calls + 1));
    const std::uint64_t how = rng.below(4);
    if (how == 3 || at == calls) {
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
    for (std::uint64_t step = 0; step < this->config_.steps; ++step) {
      const auto event = this->random_event(one.machine, rng, def, def.traced);
      if (!event || !make(one, chances, *event)) break;
    }
    Side two;
    this->to_start(two.machine, same, law, i, start);
    two.walk.reach(two.machine.world, Base::when(two.machine));
    auto ends = beside(one.walk, two, chances, rng, def);
    return Runs{std::move(one.walk), std::move(two.walk), std::move(ends)};
  }

 private:
  // One of the two, and how often each call was made in it.
  struct Side {
    Machine machine;
    Walk walk;
    std::map<std::string, std::uint64_t> likes;
  };
  // The chance of the two. A call draws from a row of its own, which is given by the call and by how many like it came
  // before: so what one caller is answered does not hang on what the others did.
  struct Chances {
    std::uint64_t seed;
    // The number of the first call; the identities of a call are counted from its number.
    std::uint64_t from;
    // The number of each call of either run, in the order they were made, those of the first run first.
    std::map<std::pair<std::string, std::uint64_t>, std::uint64_t> numbers;
  };

  // Makes the second run beside the steps of the first, and says how many steps the two have wherever the law is asked: at
  // the start, then after each turn.
  std::vector<std::pair<std::size_t, std::size_t>> beside(const Walk& first, Side& two, Chances& chances, Rng& rng,
                                                          const LawDef& def) {
    std::vector<std::pair<std::size_t, std::size_t>> ends{{0, 0}};
    const auto goes_on = [&](const Event& event, std::size_t done) {
      const bool well = make(two, chances, event);
      ends.emplace_back(done, two.walk.steps.size());
      return well;
    };
    const std::vector<Turn> all = turns(rng, first.steps.size());
    for (std::size_t at = 0; at < all.size(); ++at) {
      for (std::uint64_t own = all[at].own; own > 0; --own) {
        const auto event = this->random_event(two.machine, rng, def, def.traced);
        if (!event) continue;
        // The order in which what a call causes would come.
        rng.next();
        if (!goes_on(*event, at)) return ends;
      }
      if (at == first.steps.size()) break;
      std::optional<Event> event;
      if (!all[at].without) event = first.steps[at].event;
      if (event && all[at].changed) event = changed(*event, two, rng, def);
      if (!event) {
        ends.emplace_back(at + 1, two.walk.steps.size());
      } else if (!goes_on(*event, at + 1)) {
        break;
      }
    }
    return ends;
  }

  // The call with one of its arguments taken from another call of its rule, drawn where the second run is; empty when it
  // has none.
  std::optional<Event> changed(Event event, Side& two, Rng& rng, const LawDef& def) {
    if (event.args.empty()) return std::nullopt;
    const auto other = this->random_event(two.machine, rng, def, {event.rule});
    if (!other) return std::nullopt;
    const auto at = static_cast<std::size_t>(rng.below(event.args.size()));
    event.args[at] = other->args.at(at);
    return event;
  }

  // The event as the next call of a run; false when it stopped.
  bool make(Side& side, Chances& chances, const Event& event) {
    const std::string call = show(event);
    const std::uint64_t like = side.likes[call]++;
    const std::uint64_t next = chances.from + chances.numbers.size();
    const std::uint64_t ids = chances.numbers.try_emplace({call, like}, next).first->second * kIds;
    chance_from(side.machine, seed_for(chances.seed, call, like), ids);
    try {
      this->step(side.machine, side.walk, event);
      if (made(side.machine) > ids + kIds) {
        stop("E-RUNTIME",
             "one call took more than " + std::to_string(kIds) + " fresh ids, where two runs are compared");
      }
    } catch (...) {
      side.walk.stopped = current_diag();
      return false;
    }
    return true;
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
