// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// When a world of a trace was, and what a law asks of the time that is still to come: `t.eventually(p)`, `t.within(d, p)`.
#ifndef RT_MOMENT_HPP
#define RT_MOMENT_HPP

#include <compare>
#include <cstddef>
#include <optional>

#include "rt/time.hpp"
#include "rt/value.hpp"

namespace rt {

// Part of a world: when it came to be, and its place among the worlds of its trace; 0 is the start.
struct Moment {
  Int at = {};
  std::size_t index = 0;
  // Two worlds that say the same are equal, whenever they were.
  friend constexpr std::strong_ordering operator<=>(const Moment&, const Moment&) {
    return std::strong_ordering::equal;
  }
  friend constexpr bool operator==(const Moment&, const Moment&) {
    return true;
  }
};

// Whether `holds` is true of a world of the trace or of its tail, from the one at `here` on and no later than `within`
// after it. What neither shows nor rules out is Open.
template <class World, class F>
bool comes(const Trace<World>& trace, const Moment& here, const std::optional<Time>& within, const F& holds) {
  if (within && *within < 0_s) stop("E-CLAIM", "`within` less than nothing");
  const auto is_late = [&](Int at) {
    return within && at - here.at > within->n;
  };
  const std::size_t steps = trace.states.size();
  for (std::size_t i = here.index; i < steps + trace.tail.worlds.size(); ++i) {
    const World& world = i < steps ? trace.states[i] : trace.tail.worlds[i - steps];
    if (is_late(world.moment.at)) return false;
    if (holds(world)) return true;
  }
  // All that happens before the end of the tail was seen, and at rest nothing happens any more.
  if (trace.tail.rest || is_late(trace.tail.end)) return false;
  throw Open{};
}

}  // namespace rt

#endif  // RT_MOMENT_HPP
