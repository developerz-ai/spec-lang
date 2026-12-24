// Projected by hand from the errors of note @store that name a state (docs/contract.md section 2, "Errors"). Stand-in for spec-lang build output; change the spec, not this file.
#include "todo/store/states.hpp"

#include <algorithm>
#include <array>
#include <cstdint>
#include <vector>

#include "todo/model/unicode.hpp"
#include "todo/store/json_lexer.hpp"

namespace todo::store {
namespace {

// The states this app stores, in the order of the store.
constexpr std::array<std::string_view, 2> states{"next_no", "tasks"};

// The largest number that a store has.
constexpr std::uint64_t max_format = 1ULL << 53U;

// How many arrays and objects may stand one in another in a state that is not this app's.
constexpr int max_depth = 64;

// Reads an object, each of its values by `value(key)`: its keys, none twice, or nothing.
template <class Value>
std::optional<std::vector<std::string>> object(json::Lexer& lex, Value value) {
  std::vector<std::string> keys;
  std::string scratch;
  if (!lex.eat('{')) {
    return std::nullopt;
  }
  for (bool first = true; !lex.eat('}'); first = false) {
    if (!first && !lex.eat(',')) {
      return std::nullopt;
    }
    const auto key = lex.string(scratch);
    if (!key || !lex.eat(':') || std::ranges::contains(keys, *key)) {
      return std::nullopt;
    }
    keys.emplace_back(*key);
    if (!value(keys.back())) {
      return std::nullopt;
    }
  }
  return keys;
}

// Reads any value, with at most `depth` arrays and objects one in another: the bound keeps hostile
// input from exhausting the stack.
bool any(json::Lexer& lex, int depth) {
  if (depth == 0 && (lex.peek_is('{') || lex.peek_is('['))) {
    return false;
  }
  if (lex.peek_is('{')) {
    return object(lex, [&](std::string_view) { return any(lex, depth - 1); }).has_value();
  }
  if (lex.eat('[')) {
    for (bool first = true; !lex.eat(']'); first = false) {
      if ((!first && !lex.eat(',')) || !any(lex, depth - 1)) {
        return false;
      }
    }
    return true;
  }
  if (lex.peek_is('"')) {
    std::string scratch;
    return lex.string(scratch).has_value();
  }
  return lex.word("true") || lex.word("false") || lex.word("null") || lex.number();
}

// A name as the store writes a text.
std::string quoted(std::string_view name) {
  static constexpr std::string_view hex = "0123456789abcdef";
  std::string out = "\"";
  for (const char c : name) {
    const auto byte = static_cast<unsigned char>(c);
    if (byte < 0x20) {
      out += "\\u00";
      out += hex[byte >> 4U];
      out += hex[byte & 0xFU];
      continue;
    }
    if (c == '"' || c == '\\') {
      out += '\\';
    }
    out += c;
  }
  return out + '"';
}

}  // namespace

std::optional<std::string> other_store(std::string_view bytes) {
  if (!model::unicode::is_valid_utf8(bytes)) {
    return std::nullopt;
  }
  json::Lexer lex(bytes);
  std::uint64_t version = 0;
  const auto keys = object(lex, [&](std::string_view key) {
    if (key != "version") {
      return any(lex, max_depth);
    }
    version = lex.integer(max_format).value_or(0);
    return version > 0;
  });
  if (!keys || !lex.at_end() || version == 0) {
    return std::nullopt;
  }
  if (version > 1) {
    return "format " + std::to_string(version) +
           ", and this program knows 1: build it with a later spec-lang";
  }
  for (const std::string& key : *keys) {
    if (key != "version" && !std::ranges::contains(states, key)) {
      return "unreadable: unknown state " + quoted(key);
    }
  }
  for (const std::string_view state : states) {
    if (!std::ranges::contains(*keys, state)) {
      return "unreadable: no state " + quoted(state);
    }
  }
  return std::nullopt;
}

}  // namespace todo::store
