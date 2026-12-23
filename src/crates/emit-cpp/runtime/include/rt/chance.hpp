// What a rule or a task takes from chance. The world holds the seed, so the same calls take the same again.
#pragma once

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

}  // namespace rt
