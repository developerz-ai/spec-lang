// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/live.hpp"

#include <cstdint>
#include <limits>
#include <random>

namespace rt::live {

void start(Waiting& world, Time now) {
  Counters numbers = world.counters();
  numbers.seed = Int{std::random_device{}() & std::numeric_limits<std::uint32_t>::max()};
  world.set_counters(numbers);
  world.set_time(now);
}

std::optional<Time> next(Waiting& world) {
  const auto due = world.what_is_due();
  return due.empty() ? std::nullopt : std::optional{due.front().at};
}

bool is_busy(Waiting& world, Time until) {
  if (!world.runnable().empty()) return true;
  const auto at = next(world);
  return at && *at <= until;
}

Did advance(Waiting& world, Time until) {
  if (const auto turns = world.runnable(); !turns.empty()) {
    world.perform(turns.front());
    return Did::ran;
  }
  const auto due = world.what_is_due();
  if (due.empty() || due.front().at > until) return Did::nothing;
  world.do_first(due);
  return Did::fell;
}

}  // namespace rt::live
