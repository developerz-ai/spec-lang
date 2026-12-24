// The faults of tasks that no test lists. A law whose trace has a task that calls out is asked of more than drawn traces:
// one call that leads to such a run is followed to its end, and again with one thing going wrong at each call to the
// outside: its reply is lost, its request, every reply from there on; the process stops in it, where the law traces that;
// and what started the run comes twice.
#ifndef RT_PLANNED_HPP
#define RT_PLANNED_HPP

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "rt/choice.hpp"
#include "rt/suite.hpp"
#include "rt/task.hpp"

namespace rt::test {

// One trace whose faults are planned: a scene is a call and where it is made.
struct Point {
  std::uint64_t scene;
  Plan plan = {};
  bool twice = false;
};
// What goes wrong in a scene that made these calls to the outside, of each of which it is said whether it can be lost.
std::vector<Point> faults_of(std::uint64_t scene, const std::vector<bool>& made, bool crashes);
// The scene: the call, or without one the first thing that is due, and all that comes of it; once more when `twice`.
void follow(Tasks& ctx, const std::optional<Event>& call, bool twice);

// The suite of a program with such a law, on top of the one that its other laws have.
template <class Base>
class PlannedSuite : public Base {
 public:
  using Machine = typename Base::MachineT;
  using World = typename Base::WorldT;
  using Base::Base;

  // For each law, by its number, the rules it traces that lead to a call to the outside. A law with any is asked of
  // these traces, also when nobody can call them.
  std::map<std::size_t, std::vector<int>> calls_out;

 protected:
  using LawDef = typename Base::LawDef;
  using Asked = typename Base::Asked;
  using Walk = typename Base::Walk;

  std::uint64_t planned(std::size_t law) override {
    return points(law).size();
  }

  // The first set of the law's other parameters has what the call was given, each argument for the first parameter that
  // is left and that it is a value of.
  Asked plan(std::size_t law, std::uint64_t at, std::uint64_t i) override {
    const LawDef& def = this->laws[law];
    Followed followed = scene(law, points(law).at(at));
    // Not from the seed of the scene, which drew the arguments of the call: these would be the same again.
    Rng rng{seed_for(this->config_.seed, def.name + "#asked", i)};
    Asked asked{{std::move(followed.walk)}};
    std::vector<Dyn> given = followed.call ? followed.call->args : std::vector<Dyn>{};
    for (auto set = this->sets(def); set > 0; --set) {
      asked.bounds.push_back(this->bind(def, def.mentions, asked.runs.first, rng, given));
      given.clear();
    }
    return asked;
  }

 private:
  // How many calls are tried, each from a start of its own; the first starts from the initial world, all of them from the
  // `@given` of a law that has one.
  static constexpr std::uint64_t kScenes = 4;

  struct Followed {
    Walk walk;
    std::optional<Event> call;
    std::vector<bool> made;
  };

  const std::vector<Point>& points(std::size_t law) {
    const auto [found, is_new] = points_.try_emplace(law);
    if (!is_new || !calls_out.contains(law)) return found->second;
    for (std::uint64_t at = 0; at < kScenes; ++at) {
      try {
        const std::vector<Point> more = faults_of(at, scene(law, {at}).made, this->passing[law].crashes);
        found->second.insert(found->second.end(), more.begin(), more.end());
      } catch (...) {
        // Where a scene does not begin no call can go wrong; the drawn traces show why.
      }
    }
    return found->second;
  }

  Followed scene(std::size_t law, const Point& point) {
    const LawDef& def = this->laws[law];
    const std::uint64_t seed = seed_for(this->config_.seed, def.name + "#fault", point.scene);
    Rng rng{seed};
    Machine m;
    this->begin_at(m, law, seed);
    if (point.scene > 0 && !def.given) this->lead_on(m, rng, law);
    Followed followed{Walk{m.world, this->when(m)}, {}, {}};
    typename Base::Keeps keeps{m, followed.walk};
    m.between.traced = Traced{.watcher = &keeps, .fires = this->passing[law].fires, .planned = Planned{point.plan}};
    followed.call = this->random_event(m, rng, def, calls_out.at(law));
    try {
      const Drawing drawing{m, rng};
      follow(m, followed.call, point.twice);
    } catch (...) {
      followed.walk.stopped = current_diag();
    }
    followed.made = std::move(m.between.traced->planned->made);
    m.between.traced.reset();
    this->watch_end(m, followed.walk, law);
    return followed;
  }

  std::map<std::size_t, std::vector<Point>> points_;
};

}  // namespace rt::test

#endif  // RT_PLANNED_HPP
