// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What a rule or a task takes from chance. In a check the world holds the seed, so the same calls take the same again; in
// an app a number or a token is the system's.
#ifndef RT_CHANCE_HPP
#define RT_CHANCE_HPP

#include <cstdint>

#include "rt/id.hpp"
#include "rt/token.hpp"
#include "rt/world.hpp"

namespace rt {

// `Id.fresh()`: no two of a world are equal, and none is small.
Id fresh_id(Waiting& ctx);
// `random.int(range)`. An empty range stops E-CLAIM.
Int random_int(Waiting& ctx, const Range& range);
// `random.token()`.
Token random_token(Waiting& ctx);
// 64 bits of the system's.
std::uint64_t system_word();

}  // namespace rt

#endif  // RT_CHANCE_HPP
