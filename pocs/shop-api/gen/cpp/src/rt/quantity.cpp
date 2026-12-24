// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/quantity.hpp"

namespace rt::detail {

Text with_unit(Text number, std::string_view unit) {
  // Only a currency has a code of three capitals.
  const bool currency = unit.size() == 3 && std::ranges::all_of(unit, [](char c) { return c >= 'A' && c <= 'Z'; });
  if (currency && !number.contains('/')) return number.append(unit);
  return number.append("[").append(unit).append("]");
}

}  // namespace rt::detail
