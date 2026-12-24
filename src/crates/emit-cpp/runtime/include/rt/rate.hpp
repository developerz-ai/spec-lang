// The exact value of a Float, for an amount times a rate.
#ifndef RT_RATE_HPP
#define RT_RATE_HPP

#include "rt/exact.hpp"
#include "rt/float.hpp"

namespace rt {

// NaN and the infinities fail NotFinite; a value whose parts leave 128 bits stops E-RUNTIME.
Exact exact(Float x);

}  // namespace rt

#endif  // RT_RATE_HPP
