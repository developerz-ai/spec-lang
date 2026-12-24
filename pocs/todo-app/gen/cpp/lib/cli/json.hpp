// The `cli` library's runtime for C++ (libs/cli/real/cpp): a strict JSON reader (RFC 8259) for the store.
// It refuses what a lenient parser lets through: a key given twice, a lone surrogate, a raw control character.
// An integer literal is kept exact; a number with a fraction or an exponent is not an integer.
#ifndef LIB_CLI_JSON_HPP
#define LIB_CLI_JSON_HPP

#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "rt/int.hpp"

namespace lib::cli {

struct JsonEntry;

struct Json {
  enum class Kind { Null, Bool, Number, String, Array, Object } kind = Kind::Null;
  bool boolean = false;
  // Set when the number is an integer literal that the runtime's Int holds.
  std::optional<rt::Int> integer = {};
  std::string string = {};
  // Lists of what holds a Json again: no default is written, since not every compiler makes one of an open type.
  std::vector<Json> items;
  // In written order; no key twice.
  std::vector<JsonEntry> entries;

  static Json of(Kind kind);
  const Json* get(std::string_view key) const;
};

struct JsonEntry {
  std::string key;
  Json value;
};

// The document, or nothing when the text is not one JSON value. The text must be valid UTF-8.
std::optional<Json> read_json(std::string_view text);
// Whether the reader comes to the end of a document: false when it is nested too deep.
bool is_readable(std::string_view document);

}  // namespace lib::cli

#endif  // LIB_CLI_JSON_HPP
