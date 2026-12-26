// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What happens in a run of a program in which something waits: the name a test begins under, and a trace, which is one
// choice after another, each drawn as the engine draws it.
#ifndef RT_CHOICE_HPP
#define RT_CHOICE_HPP

#include <cstdint>
#include <functional>
#include <initializer_list>
#include <memory>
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
  // But only while nothing waits: the law says by when something comes.
  bool prompt;
  // The process may stop.
  bool crashes;
  // The timers that fire, by the numbers of their rules.
  std::vector<int> fires;
  // The tasks of which no run can be in it.
  std::vector<int> elsewhere = {};
};

// One of the calls that lead to the start of a trace, and some of what it causes.
void lead(Waiting& ctx, Rng& rng, const Event& event);
// What happens next in a trace, a call only where one `can` be made, which is still to be drawn; `lengths` are all that
// the program names, ascending; `kept` gives those that the world holds, in a close trace alone. Empty when nothing can
// happen.
std::optional<Choice> draw_choice(Waiting& ctx, Rng& rng, const Passing& passing, const std::vector<Time>& lengths,
                                  bool can_call, const std::function<std::vector<Int>()>& kept);
// It happens, in the orders of `ctx`; `crash` is the call that a crash is. False when there is no such thing here.
bool happens(Waiting& ctx, const Choice& choice, const std::optional<int>& crash);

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
    // Each trace has a seed of its own; one that was said where it starts goes on.
    m.between.goes_on = false;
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

  std::optional<Choice> next(Machine& m, Rng& rng, std::size_t law, Close* close) override {
    const typename Base::LawDef& def = this->laws[law];
    const std::vector<int>& rules = close != nullptr ? close->rules() : def.traced;
    const bool can_call = !this->callable(m.world, rules).empty();
    std::function<std::vector<Int>()> kept;
    if (close != nullptr)
      kept = [&] {
        return times(m.world);
      };
    std::optional<Choice> choice = draw_choice(m, rng, passing[law], lengths, can_call, kept);
    if (choice && choice->kind == Choice::Kind::call)
      choice->event = this->random_event(m, rng, def, rules, close).value();
    return choice;
  }
  // The lengths of time that a world holds, as a place without a label knows them.
  std::vector<Int> times([[maybe_unused]] const World& world) const {
    typename Base::SightsT there;
    there.see([&](typename Base::SeenT& seen) { this->see_world(world, seen); });
    if constexpr (requires { there.from(0).of.lengths; }) {
      return there.from(0).of.lengths;
    } else {
      return {};
    }
  }
  bool does(Machine& m, Walk&, const Choice& choice, Rng& rng) override {
    const Drawing drawing{m, rng};
    if (choice.kind != Choice::Kind::call) return happens(m, choice, crash);
    return this->has_owned(m.world, choice.event) && make(choice.event, [&] { m.begin(choice.event); });
  }
  std::unique_ptr<typename Base::Watching> watching(Machine& m, Walk& walk, std::size_t law) const override {
    return std::make_unique<Traces>(m, walk, passing[law]);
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

 private:
  // A machine whose steps are those of a walk, while the outside may fail.
  class Traces final : public Base::Watching {
   public:
    Traces(Machine& machine, Walk& walk, const Passing& passing) : machine_(machine), keeps_(machine, walk) {
      machine_.between.traced = Traced{&keeps_, passing.fires, true, passing.crashes};
    }
    ~Traces() override {
      machine_.between.traced.reset();
    }

   private:
    Machine& machine_;
    Keeps keeps_;
  };
};

}  // namespace rt::test

#endif  // RT_CHOICE_HPP
