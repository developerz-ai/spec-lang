// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// A text that nobody can guess.
#ifndef RT_TOKEN_HPP
#define RT_TOKEN_HPP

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

#endif  // RT_TOKEN_HPP
