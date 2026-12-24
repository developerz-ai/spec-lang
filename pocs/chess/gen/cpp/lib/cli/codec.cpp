// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store's file format.
#include "lib/cli/codec.hpp"

#include <algorithm>
#include <optional>
#include <set>
#include <utility>

#include "lib/cli/journal.hpp"

namespace lib::cli {

namespace {

using rt::Data;
using rt::meta::Kind;
using rt::meta::Type;

// The number of the format.
const rt::Int kFormat{1};

// The largest magnitude of a stored Int: a store constraint, not a language rule.
const rt::Int kMaxInt{9007199254740992LL};

bool is_beyond(const rt::Int& number) {
  return number > kMaxInt || number < -kMaxInt;
}

// Whether a value of the type can be `null`, so that `Some` of it has to say that it is there.
bool nullable(const Type& type) {
  return type.kind == Kind::Option || type.kind == Kind::Unit;
}

// A map stored as the list of its records: its values are records whose first field has the key's type.
bool keyed_records(const Type& map) {
  const Type& value = (*map.args.at(1))();
  return value.kind == Kind::Record && !value.fields.empty() && value.fields.front().type == map.args.at(0);
}

void encode_fields(std::string& out, const std::vector<rt::meta::Field>& fields, const std::vector<Data>& values,
                   Digits digits) {
  out.push_back('{');
  for (std::size_t i = 0; i < fields.size(); ++i) {
    if (i > 0) out.push_back(',');
    quote(out, fields[i].name);
    out.push_back(':');
    encode(out, (*fields[i].type)(), values.at(i), digits);
  }
  out.push_back('}');
}

std::string quoted(std::string_view text) {
  std::string out;
  quote(out, text);
  return out;
}

std::string encoded(const Type& type, const Data& data) {
  std::string out;
  encode(out, type, data, Digits::all);
  return out;
}

}  // namespace

void encode(std::string& out, const Type& type, const Data& data, Digits digits) {
  switch (type.kind) {
    case Kind::Unit:
      out += "null";
      return;
    case Kind::Bool:
      out += data.boolean() ? "true" : "false";
      return;
    case Kind::Int:
      if (digits == Digits::stored && is_beyond(data.integer())) throw Full{};
      out += rt::to_string(data.integer());
      return;
    case Kind::Text:
      quote(out, data.text());
      return;
    // Its nanoseconds have more digits than most readers of JSON keep of a number.
    case Kind::Time:
      quote(out, rt::to_string(data.integer()));
      return;
    case Kind::Option:
      if (data.is_none()) {
        out += "null";
      } else if (const Type& of = (*type.args.at(0))(); nullable(of)) {
        out += "{\"some\":";
        encode(out, of, data.some(), digits);
        out.push_back('}');
      } else {
        encode(out, of, data.some(), digits);
      }
      return;
    case Kind::List:
    case Kind::Set:
    case Kind::Tuple: {
      out.push_back('[');
      const auto& items = data.items();
      for (std::size_t i = 0; i < items.size(); ++i) {
        if (i > 0) out.push_back(',');
        encode(out, (*type.args.at(type.kind == Kind::Tuple ? i : 0))(), items[i], digits);
      }
      out.push_back(']');
      return;
    }
    case Kind::Map: {
      const Type& key = (*type.args.at(0))();
      const Type& value = (*type.args.at(1))();
      const auto& entries = data.entries();
      const bool keyed = keyed_records(type) && std::ranges::all_of(entries, [&](const auto& e) {
        return encoded(key, e.first) == encoded(key, e.second.values().at(0));
      });
      out.push_back('[');
      for (std::size_t i = 0; i < entries.size(); ++i) {
        if (i > 0) out.push_back(',');
        if (keyed) {
          encode(out, value, entries[i].second, digits);
        } else {
          out.push_back('[');
          encode(out, key, entries[i].first, digits);
          out.push_back(',');
          encode(out, value, entries[i].second, digits);
          out.push_back(']');
        }
      }
      out.push_back(']');
      return;
    }
    case Kind::Record:
      encode_fields(out, type.fields, data.values(), digits);
      return;
    case Kind::Sum: {
      const auto& variant = type.variants.at(data.variant());
      if (variant.fields.empty()) {
        quote(out, variant.name);
      } else {
        out.push_back('{');
        quote(out, variant.name);
        out.push_back(':');
        encode_fields(out, variant.fields, data.values(), digits);
        out.push_back('}');
      }
      return;
    }
    case Kind::Journal:
      encode_journal(out, type.journal(), data);
      return;
  }
}

namespace {

// Where the reader stands in what it reads: a chain to its root, on the stack.
struct Place {
  const Place* in = nullptr;
  std::string_view name = {};
  std::optional<std::size_t> index = {};

  std::string text() const {
    const std::string before = in == nullptr ? std::string{} : in->text();
    if (index) return before + "[" + std::to_string(*index) + "]";
    return before.empty() || name.empty() ? before + std::string{name} : before + "." + std::string{name};
  }
};

[[noreturn]] void refuse(const Place& at, std::string why) {
  throw Unfit{at.text(), std::move(why)};
}

[[noreturn]] void other(const Type& type, const Place& at) {
  refuse(at, "expected " + type.wanted);
}

const Json& expect(Json::Kind kind, const Type& type, const Json& json, const Place& at) {
  if (json.kind != kind) other(type, at);
  return json;
}

// Whether two of these values are the same.
bool has_two(std::vector<std::string> written) {
  std::ranges::sort(written);
  return std::ranges::adjacent_find(written) != written.end();
}

class Reader {
 public:
  // `asked`: from somebody who asks, and may leave out an Option. A store has every field.
  explicit Reader(bool asked) : asked_(asked) {}

  Data value(const Type& type, const Json& json, const Place& at) const {
    Data value = shape(type, json, at);
    // Whoever asks is told of the innermost value that is wrong; a store is right or it is not.
    const bool is_checked = asked_ || at.in == nullptr || type.kind == Kind::Int;
    if (is_checked && type.conforms && !type.conforms(value)) other(type, at);
    return value;
  }

 private:
  Data shape(const Type& type, const Json& json, const Place& at) const {
    switch (type.kind) {
      case Kind::Unit:
        expect(Json::Kind::Null, type, json, at);
        return Data{rt::unit};
      case Kind::Bool:
        return Data{expect(Json::Kind::Bool, type, json, at).boolean};
      case Kind::Int:
        if (!expect(Json::Kind::Number, type, json, at).is_whole) other(type, at);
        if (!json.integer || is_beyond(*json.integer)) refuse(at, "an integer beyond 2^53");
        return Data{*json.integer};
      case Kind::Text: {
        const std::string& text = expect(Json::Kind::String, type, json, at).string;
        if (type.read == nullptr) return Data{text};
        if (auto value = type.read(text)) return *std::move(value);
        other(type, at);
      }
      case Kind::Time:
        return Data{whole(type, json, at)};
      case Kind::Option: {
        if (json.kind == Json::Kind::Null) return Data::none();
        const Type& of = (*type.args.at(0))();
        if (!nullable(of)) return Data::some(value(of, json, at));
        const Json* some = json.entries.size() == 1 ? json.get("some") : nullptr;
        if (some == nullptr) other(type, at);
        return Data::some(value(of, *some, at));
      }
      case Kind::List:
      case Kind::Set:
        return items(type, expect(Json::Kind::Array, type, json, at), at);
      case Kind::Tuple: {
        if (expect(Json::Kind::Array, type, json, at).items.size() != type.args.size()) other(type, at);
        std::vector<Data> all;
        for (std::size_t i = 0; i < json.items.size(); ++i) {
          all.push_back(value((*type.args[i])(), json.items[i], {.in = &at, .index = i}));
        }
        return Data::items(std::move(all));
      }
      case Kind::Map:
        return entries(type, expect(Json::Kind::Array, type, json, at), at);
      case Kind::Record:
        return Data::fields(0, fields(type.fields, expect(Json::Kind::Object, type, json, at), at));
      case Kind::Sum:
        return variant(type, json, at);
      case Kind::Journal:
        return decode_journal(type.journal(), json);
    }
    refuse(at, "a value of no kind");
  }

  // A string with a whole number as it is written: no `+`, no zero before it, no `-0`.
  static rt::Int whole(const Type& type, const Json& json, const Place& at) {
    const auto number = read_json(expect(Json::Kind::String, type, json, at).string);
    if (!number || !number->integer || rt::to_string(*number->integer) != json.string) other(type, at);
    return *number->integer;
  }

  Data items(const Type& type, const Json& json, const Place& at) const {
    const Type& of = (*type.args.at(0))();
    std::vector<Data> all;
    std::vector<std::string> seen;
    for (std::size_t i = 0; i < json.items.size(); ++i) {
      all.push_back(value(of, json.items[i], {.in = &at, .index = i}));
      if (type.kind == Kind::Set) seen.push_back(encoded(of, all.back()));
    }
    if (has_two(std::move(seen))) refuse(at, "an element twice");
    return Data::items(std::move(all));
  }

  Data entries(const Type& type, const Json& json, const Place& at) const {
    const Type& key = (*type.args.at(0))();
    std::vector<std::pair<Data, Data>> all;
    std::set<std::string> keys;
    for (std::size_t i = 0; i < json.items.size(); ++i) {
      const Place here{.in = &at, .index = i};
      all.push_back(entry(type, json.items[i], here));
      if (!keys.insert(encoded(key, all.back().first)).second) refuse(here, "a key twice");
    }
    return Data::entries(std::move(all));
  }

  std::pair<Data, Data> entry(const Type& map, const Json& json, const Place& at) const {
    const Type& of = (*map.args.at(1))();
    if (json.kind == Json::Kind::Object && keyed_records(map)) {
      Data record = value(of, json, at);
      Data key = record.values().at(0);
      return {std::move(key), std::move(record)};
    }
    if (json.kind != Json::Kind::Array || json.items.size() != 2) refuse(at, "not an entry");
    Data key = value((*map.args.at(0))(), json.items[0], {.in = &at, .index = 0});
    return {std::move(key), value(of, json.items[1], {.in = &at, .index = 1})};
  }

  std::vector<Data> fields(const std::vector<rt::meta::Field>& fields, const Json& json, const Place& at) const {
    for (const auto& [name, item] : json.entries) {
      const bool is_known = std::ranges::find(fields, name, &rt::meta::Field::name) != fields.end();
      if (!is_known) refuse({.in = &at, .name = name}, "no field of this record");
    }
    std::vector<Data> all;
    for (const auto& field : fields) {
      const Type& type = (*field.type)();
      const Place here{.in = &at, .name = field.name};
      if (const Json* item = json.get(field.name)) {
        all.push_back(value(type, *item, here));
      } else if (asked_ && type.kind == Kind::Option) {
        all.push_back(Data::none());
      } else {
        refuse(here, missing(type));
      }
    }
    return all;
  }

  Data variant(const Type& type, const Json& json, const Place& at) const {
    const bool has_fields = json.kind == Json::Kind::Object && json.entries.size() == 1;
    if (!has_fields) expect(Json::Kind::String, type, json, at);
    const std::string& name = has_fields ? json.entries.front().key : json.string;
    const auto found = std::ranges::find(type.variants, name, &rt::meta::Variant::name);
    if (found == type.variants.end() || found->fields.empty() == has_fields) other(type, at);
    const auto number = static_cast<std::size_t>(found - type.variants.begin());
    if (!has_fields) return Data::fields(number, {});
    const Place here{.in = &at, .name = name};
    const Json& inner = expect(Json::Kind::Object, type, json.entries.front().value, at);
    return Data::fields(number, fields(found->fields, inner, here));
  }

  bool asked_;
};

}  // namespace

std::string missing(const Type& type) {
  return "missing: " + type.wanted;
}

void quote(std::string& out, std::string_view text) {
  static const char* const hex = "0123456789abcdef";
  out.push_back('"');
  for (const char c : text) {
    const auto byte = static_cast<unsigned char>(c);
    if (c == '"' || c == '\\') {
      out.push_back('\\');
      out.push_back(c);
    } else if (byte < 0x20) {
      out += "\\u00";
      out.push_back(hex[byte >> 4U]);
      out.push_back(hex[byte & 0xFU]);
    } else {
      out.push_back(c);
    }
  }
  out.push_back('"');
}

Data decode(const Type& type, const Json& json) {
  return Reader{false}.value(type, json, {});
}

Data decode_asked(const Type& type, const Json& json, std::string_view name) {
  return Reader{true}.value(type, json, {.name = name});
}

std::vector<std::size_t> layout(const std::vector<rt::meta::State>& states) {
  const auto collection = [&](std::size_t i) {
    const Kind kind = (*states[i].type)().kind;
    return kind == Kind::List || kind == Kind::Set || kind == Kind::Map;
  };
  std::vector<std::size_t> out;
  for (const bool want : {false, true}) {
    for (std::size_t i = 0; i < states.size(); ++i) {
      if (collection(i) == want) out.push_back(i);
    }
  }
  return out;
}

void encode_states(std::string& out, const std::vector<rt::meta::State>& states, const std::vector<std::size_t>& which,
                   const Data& values) {
  for (const std::size_t i : which) {
    out.push_back(',');
    quote(out, states[i].key);
    out.push_back(':');
    encode(out, (*states[i].type)(), values.values().at(i));
  }
}

void expect_states(const std::vector<rt::meta::State>& states, const Json& object,
                   const std::vector<std::string_view>& own) {
  for (const auto& [key, value] : object.entries) {
    const bool is_own = std::ranges::find(own, key) != own.end();
    if (!is_own && std::ranges::find(states, key, &rt::meta::State::key) == states.end()) {
      throw OtherStates{"unknown state " + quoted(key)};
    }
  }
  for (const std::size_t i : layout(states)) {
    if (object.get(states[i].key) == nullptr) throw OtherStates{"no state " + quoted(states[i].key)};
  }
}

Data decode_states(const std::vector<rt::meta::State>& states, const Json& object) {
  std::vector<Data> values;
  for (const auto& state : states) values.push_back(decode((*state.type)(), *object.get(state.key)));
  return Data::fields(0, std::move(values));
}

std::string document(std::string_view members) {
  std::string out = "{\"version\":" + rt::to_string(kFormat);
  out += members;
  out += "}\n";
  if (!is_readable(out)) throw Full{};
  return out;
}

void expect_version(const Json& json) {
  const Json* version = json.kind == Json::Kind::Object ? json.get("version") : nullptr;
  if (version == nullptr || version->kind != Json::Kind::Number || !version->integer) throw Unfit{};
  if (*version->integer < kFormat || *version->integer > kMaxInt) throw Unfit{};
  if (*version->integer > kFormat) {
    throw OtherVersion{"format " + rt::to_string(*version->integer) + ", and this program knows " +
                       rt::to_string(kFormat) + ": build it with a later spec-lang"};
  }
}

std::string encode_world(const rt::meta::App& app, const Data& world) {
  std::string members;
  encode_states(members, app.states, layout(app.states), world);
  return document(members);
}

Data decode_world(const rt::meta::App& app, const Json& json) {
  expect_version(json);
  expect_states(app.states, json, {"version"});
  return decode_states(app.states, json);
}

}  // namespace lib::cli
