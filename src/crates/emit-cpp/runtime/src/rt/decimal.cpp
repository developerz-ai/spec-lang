#include "rt/decimal.hpp"

namespace rt::detail {

Text decimal(Int n, int scale) {
  Text digits = to_string(n);
  const Text sign = n < Int{0} ? "-" : "";
  digits.erase(0, sign.size());
  const auto after = static_cast<std::size_t>(scale);
  if (digits.size() <= after) digits.insert(0, after + 1 - digits.size(), '0');
  if (after > 0) digits.insert(digits.size() - after, ".");
  return sign + digits;
}

}  // namespace rt::detail
