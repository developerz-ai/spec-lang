// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The world of an app in which something waits. The time is the system's, chance too, and of what may run next the first
// does.
#ifndef RT_LIVE_HPP
#define RT_LIVE_HPP

#include <optional>

#include "rt/world.hpp"

namespace rt::live {

// What one step was: something that was ready, or something that fell due.
enum class Did { nothing, ran, fell };

// The world begins: no timer was due before now.
void start(Waiting& world, Time now);
// When the next thing falls due.
std::optional<Time> next(Waiting& world);
// Whether `advance` would do something.
bool is_busy(Waiting& world, Time until);
// Does the first thing that is ready, else the first that is due at `until` or before.
Did advance(Waiting& world, Time until);

}  // namespace rt::live

#endif  // RT_LIVE_HPP
