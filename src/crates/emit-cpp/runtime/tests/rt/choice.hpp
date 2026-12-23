// What happens in a run of a program in which something waits: the name a test begins under, and a trace, which is one
// choice after another, each drawn as the engine draws it.
#pragma once

#include <cstdint>
#include <functional>
#include <initializer_list>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "rt/suite.hpp"
#include "rt/world.hpp"

namespace rt::test {

// `shop.sells(3, _)`: a test with its arguments, `_` for one that takes its default.
std::string named(const char* test, std::initializer_list<Text> args);
// A run of a test begins: by its name it has its numbers, and the order in which things overtake each other.
void begins(Waiting& ctx, const std::string& name);

// What a trace of a law has beside calls.
struct Passing {
  // Time passes.
  bool timed;
  // The process may stop.
  bool crashes;
  // The timers that fire, by the numbers of their rules.
  std::vector<int> fires;
};

// What there is to choose from in the traces of a law.
struct Choices {
  const Passing& passing;
  // Every length of time that the program names, ascending.
  const std::vector<Time>& lengths;
  // The call that a crash is.
  std::optional<int> crash;
  // Draws a call; empty where the law calls nothing itself.
  std::function<Event()> call;
};

// One of the calls that lead to the start of a trace, and some of what it causes.
void lead(Waiting& ctx, Rng& rng, const Event& event);
// One choice. False when nothing can happen.
bool choose(Waiting& ctx, Rng& rng, const Choices& from);

template <class Machine, class World, class Typed>
class WaitingSuite : public Suite<Machine, World, Typed> {
 public:
  using Base = Suite<Machine, World, Typed>;
  using Base::Base;

  // For each law, by its number.
  std::vector<Passing> passing;
  std::vector<Time> lengths;
  std::optional<int> crash;

 protected:
  using Walk = typename Base::Walk;

  void prepare(Machine& m) const override {
    m.between.base = this->config_.seed;
  }

  void to_start(Machine& m, Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) override {
    const typename Base::LawDef& def = this->laws[law];
    budget::refill();
    prepare(m);
    m.seed_world(seed_for(this->config_.seed, def.name + "#world", i));
    if (start) {
      m.stand(*start);
    } else {
      for (auto calls = this->leading(rng, def); calls > 0; --calls) {
        lead(m, rng, this->random_event(m, rng, def, def.start));
      }
    }
    m.forget();
  }

  void step(Machine& m, Walk& walk, const Event& event) override {
    Keeps keeps{m, walk};
    m.between.traced = Traced{&keeps, {}, true, false};
    m.begin(event);
    m.between.traced.reset();
  }

  Walk generate(Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) override {
    const typename Base::LawDef& def = this->laws[law];
    Machine m;
    to_start(m, rng, law, i, start);
    Walk walk{{}, {m.world}};
    Keeps keeps{m, walk};
    m.between.traced = Traced{&keeps, passing[law].fires, true, passing[law].crashes};
    Choices from{passing[law], lengths, crash, {}};
    if (!def.traced.empty())
      from.call = [&] {
        return this->random_event(m, rng, def, def.traced);
      };
    try {
      for (std::uint64_t step = 0; step < this->config_.steps && choose(m, rng, from); ++step) {
      }
    } catch (...) {
      walk.stopped = current_diag();
    }
    return walk;
  }

 private:
  // Keeps each step of a trace with the world after it.
  class Keeps final : public Watcher {
   public:
    Keeps(const Machine& machine, Walk& walk) : machine_(machine), walk_(walk) {}
    void happened(const Event& event, const Reply& reply, Time at) override {
      walk_.steps.push_back({event, reply, at.n});
      walk_.worlds.push_back(machine_.world);
    }
    bool unmoved() const override {
      return machine_.world == walk_.worlds.back();
    }

   private:
    const Machine& machine_;
    Walk& walk_;
  };
};

}  // namespace rt::test
