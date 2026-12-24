// The `cli` library's runtime for C++ (libs/cli/real/cpp): a strict JSON reader (RFC 8259) for the store.
// It refuses what a lenient parser lets through: a key given twice, a lone surrogate, a raw control character.
// An integer literal is kept exact; a number with a fraction or an exponent is not an integer.
#ifndef LIB_CLI_JSON_HPP
#define LIB_CLI_JSON_HPP

#include <expected>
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
  // The number has no fraction and no exponent.
  bool is_whole = false;
  // Set when it is whole and the runtime's Int holds it.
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

// Why a text is no document: it is not JSON, an object in it has a key twice, or it is nested deeper than the reader goes.
enum class Problem { syntax, twice, deep };

// The document. The text must be valid UTF-8.
std::expected<Json, Problem> read_json(std::string_view text);
// Whether the reader comes to the end of a document: false when it is nested too deep.
bool is_readable(std::string_view document);

}  // namespace lib::cli

#endif  // LIB_CLI_JSON_HPP
