// What happens in a run of a program in which something waits: the name a test begins under, and a trace, which is one
// choice after another, each drawn as the engine draws it.
#ifndef RT_CHOICE_HPP
#define RT_CHOICE_HPP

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

// While it lives, every order is drawn from the trace's own stream.
class Drawing {
 public:
  Drawing(Waiting& ctx, Rng& rng) : ctx_(ctx), rng_(rng) {
    ctx_.between.order = rng_;
  }
  ~Drawing() {
    if (ctx_.between.order) rng_ = *ctx_.between.order;
    ctx_.between.order.reset();
  }
  Drawing(const Drawing&) = delete;
  Drawing& operator=(const Drawing&) = delete;

 private:
  Waiting& ctx_;
  Rng& rng_;
};

// What a trace of a law has beside calls.
struct Passing {
  // Time passes.
  bool timed;
  // The process may stop.
  bool crashes;
  // The timers that fire, by the numbers of their rules.
  std::vector<int> fires;
  // The tasks of which no run can be in it.
  std::vector<int> elsewhere = {};
};

// What there is to choose from in the traces of a law.
struct Choices {
  const Passing& passing;
  // Every length of time that the program names, ascending.
  const std::vector<Time>& lengths;
  // The call that a crash is.
  std::optional<int> crash;
  // Whether something can be called now, and a drawn call.
  Thunk<bool> can_call;
  Thunk<Event> call;
};

// One of the calls that lead to the start of a trace, and some of what it causes.
void lead(Waiting& ctx, Rng& rng, const Event& event);
// One choice. False when nothing can happen.
bool choose(Waiting& ctx, Rng& rng, const Choices& from);

// The suite of a program in which something waits, on top of the one that every program has.
template <class Base>
class WaitingSuite : public Base {
 public:
  using Machine = typename Base::MachineT;
  using World = typename Base::WorldT;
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

  std::optional<Diag> stranger(const Machine& m, std::size_t law) const override {
    if constexpr (requires { m.task(0); }) {
      for (const int task : passing[law].elsewhere) {
        if (m.task(task)->lives(m)) {
          return Diag{"E-OPEN", "a run waits in this world, and " + this->laws[law].name + " does not trace its task"};
        }
      }
    }
    return std::nullopt;
  }

  void to_start(Machine& m, Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) override {
    const typename Base::LawDef& def = this->laws[law];
    begin_at(m, law, seed_for(this->config_.seed, def.name + "#world", i));
    // What is under way in the world of a `@given` goes on.
    if (def.given) return;
    if (start) {
      m.stand(*start);
    } else {
      lead_on(m, rng, law);
    }
  }
  // A machine for a trace of a law whose chance is `seed`: in the world of its `@given`, or in the initial one.
  void begin_at(Machine& m, std::size_t law, std::uint64_t seed) {
    budget::refill();
    prepare(m);
    if (this->laws[law].given) this->laws[law].given(*this, m);
    m.seed_world(seed);
  }
  // On to where random calls lead from there, with nothing under way.
  void lead_on(Machine& m, Rng& rng, std::size_t law) {
    const typename Base::LawDef& def = this->laws[law];
    for (auto calls = this->leading(rng, def); calls > 0; --calls) {
      const auto event = this->random_event(m, rng, def, def.start);
      if (!event) break;
      lead(m, rng, *event);
    }
    m.forget();
  }

  void step(Machine& m, Walk& walk, const Event& event) override {
    Keeps keeps{m, walk};
    m.between.traced = Traced{&keeps, {}, true, false};
    if (this->has_owned(m.world, event)) make(event, [&] { m.begin(event); });
    m.between.traced.reset();
  }

  void choose(Machine& m, Walk& walk, Rng& rng, std::size_t law, std::uint64_t most) override {
    const typename Base::LawDef& def = this->laws[law];
    Keeps keeps{m, walk};
    m.between.traced = Traced{&keeps, passing[law].fires, true, passing[law].crashes};
    const auto can_call = [&] {
      return !this->callable(m.world, def.traced).empty();
    };
    const auto call = [&] {
      return this->random_event(m, rng, def, def.traced).value();
    };
    const Choices from{passing[law], lengths, crash, can_call, call};
    try {
      while (most > 0 && test::choose(m, rng, from)) --most;
    } catch (...) {
      walk.stopped = current_diag();
    }
    m.between.traced.reset();
  }

  // Keeps each step of a trace with the world after it.
  class Keeps final : public Watcher {
   public:
    Keeps(const Machine& machine, Walk& walk) : machine_(machine), walk_(walk) {}
    void happened(const Event& event, const Reply& reply, Time at) override {
      walk_.steps.push_back({event, reply, at.n});
      walk_.reach(machine_.world, at.n);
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

#endif  // RT_CHOICE_HPP
