// An address.
#pragma once

#include "rt/value.hpp"

namespace rt {

struct Url {
  Text text;
  friend std::strong_ordering operator<=>(const Url&, const Url&) = default;
  friend bool operator==(const Url&, const Url&) = default;
  friend Text show(const Url& value) {
    return "url" + show(value.text);
  }
};

}  // namespace rt
