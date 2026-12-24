// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// The name of a thing: a number nobody calculates with.
#ifndef RT_ID_HPP
#define RT_ID_HPP

#include "rt/value.hpp"

namespace rt {

struct Id {
  Int n;
  friend constexpr std::strong_ordering operator<=>(Id, Id) = default;
  friend constexpr bool operator==(Id, Id) = default;
  // `Id(7)`.
  friend Text show(Id id) {
    return "Id(" + show(id.n) + ")";
  }
};

}  // namespace rt

#endif  // RT_ID_HPP
