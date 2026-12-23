#include "rt/rate.hpp"

#include <bit>
#include <cmath>

namespace rt {

Exact exact(Float x) {
  if (!std::isfinite(x.value())) fail("NotFinite");
  // size * 2^power, the size odd.
  int power = 0;
  auto size = static_cast<std::uint64_t>(std::ldexp(std::abs(std::frexp(x.value(), &power)), 53));
  if (size == 0) return {};
  const int zeros = std::countr_zero(size);
  size >>= zeros;
  power += zeros - 53;
  const bool negative = x.value() < 0;
  if (power < 0) {
    if (power < -126) detail::too_large();
    return Exact::of(detail::with_sign(negative, size)) / Exact::of(detail::with_sign(false, uint128{1} << -power));
  }
  if (power > 127 || size > ~uint128{0} >> power) detail::too_large();
  return Exact::of(detail::with_sign(negative, uint128{size} << power));
}

}  // namespace rt
