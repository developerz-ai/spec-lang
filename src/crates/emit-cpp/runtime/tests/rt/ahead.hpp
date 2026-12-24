// What comes after a trace of a law that says `eventually` or `within`, in a program in which something waits: nobody
// calls any more, nothing goes wrong and nothing is drawn. What waits runs, and what is due happens at its time.
#ifndef RT_AHEAD_HPP
#define RT_AHEAD_HPP

#include <cstddef>
#include <optional>
#include <vector>

#include "rt/choice.hpp"
#include "rt/suite.hpp"
#include "rt/world.hpp"

namespace rt::test {

// How far it was watched.
struct Watched {
  // All that happens before this time was seen.
  Time end = {};
  // Nothing happens any more that would change anything.
  bool rest = false;
};
// `longest`: no question of the law goes further than so many nanoseconds. `timeless`: the rules of timers that, where they change
// nothing, change nothing at a later time either. `changed` says whether a step since it was last asked changed something.
Watched watch(Waiting& ctx, const std::optional<Int>& longest, const std::vector<int>& timeless, Thunk<bool> changed);

// The suite of a program with such a law, on top of the one that its other laws have.
template <class Base>
class AheadSuite : public Base {
 public:
  using Machine = typename Base::MachineT;
  using World = typename Base::WorldT;
  using Base::Base;

  // The rules of timers, by their numbers, that ask no handler: neither the clock nor chance.
  std::vector<int> timeless;

 protected:
  using Walk = typename Base::Walk;

  void look_ahead(Machine& m, Walk& walk, std::size_t law) override {
    Tells tells{m, walk};
    m.between.traced = Traced{&tells, this->passing[law].fires};
    const Watched watched = watch(m, this->laws[law].longest, timeless, [&] { return tells.changed(); });
    walk.tail.end = watched.end.n;
    walk.tail.rest = watched.rest;
    m.between.traced.reset();
  }

 private:
  // Keeps the world after each thing that happens behind the last step.
  class Tells final : public Watcher {
   public:
    Tells(const Machine& machine, Walk& walk) : machine_(machine), walk_(walk) {}
    void happened(const Event&, const Reply&, Time at) override {
      changed_ = changed_ || !unmoved();
      World world = machine_.world;
      world.moment = {at.n, walk_.worlds.size() + walk_.tail.worlds.size()};
      walk_.tail.worlds.push_back(std::move(world));
    }
    bool unmoved() const override {
      return machine_.world == (walk_.tail.worlds.empty() ? walk_.worlds : walk_.tail.worlds).back();
    }
    bool changed() {
      return std::exchange(changed_, false);
    }

   private:
    const Machine& machine_;
    Walk& walk_;
    bool changed_ = false;
  };
};

}  // namespace rt::test

#endif  // RT_AHEAD_HPP
