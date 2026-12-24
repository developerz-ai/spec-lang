// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// An address.
#ifndef RT_URL_HPP
#define RT_URL_HPP

#include <optional>
#include <string_view>

#include "rt/value.hpp"

namespace rt {

// In the normal form of the URL standard, which whoever makes one has seen to: equal ones are one text, and each part
// only has to be cut out of it.
struct Url {
  Text text;
  friend std::strong_ordering operator<=>(const Url&, const Url&) = default;
  friend bool operator==(const Url&, const Url&) = default;
  friend Text show(const Url& value) {
    return "url" + show(value.text);
  }
};

// The address that a text is, when it is written as a literal has it: with a host, in the normal form of the URL
// standard, and without a `\` and a brace.
std::optional<Url> read_url(std::string_view text);

// `https`.
Text scheme(const Url& url);
// `a.example`, and `[::1]` with its brackets.
Text host(const Url& url);
Option<Int> port(const Url& url);
// `/a/b`, or nothing where nothing follows the host.
Text path(const Url& url);
Option<Text> query(const Url& url);
Option<Text> fragment(const Url& url);

}  // namespace rt

#endif  // RT_URL_HPP
