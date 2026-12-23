// A text that nobody can guess.
#pragma once

#include "rt/value.hpp"

namespace rt {

struct Token {
  Text text;
  friend std::strong_ordering operator<=>(const Token&, const Token&) = default;
  friend bool operator==(const Token&, const Token&) = default;
  friend Text show(const Token& value) {
    return "Token(" + show(value.text) + ")";
  }
};

}  // namespace rt
