// The `cli` library's runtime for C++ (libs/cli/real/cpp): the journal of a run in the store.
#include "lib/cli/journal.hpp"

#include <algorithm>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/codec.hpp"

namespace lib::cli {

namespace {

using rt::Data;
using rt::meta::ErrorData;
using rt::meta::Journal;
using rt::meta::Kind;
using rt::meta::Type;

const Type& int_type() {
  static const Type type{.kind = Kind::Int};
  return type;
}
const Type& time_type() {
  static const Type type{.kind = Kind::Time};
  return type;
}

const ErrorData* error_of(const Journal& journal, std::string_view name) {
  const auto found = std::ranges::find(journal.errors, name, &ErrorData::name);
  return found == journal.errors.end() ? nullptr : &*found;
}

// `"NoQuote"`, or its data by names or by places: `{"Lost":{"why":"strike"}}`, `{"Late":[3]}`.
void encode_failure(std::string& out, const Journal& journal, const Data& failure) {
  const auto& told = failure.items();
  const std::string& name = told.at(0).text();
  const ErrorData* error = error_of(journal, name);
  if (error == nullptr) return quote(out, name);
  out.push_back('{');
  quote(out, name);
  out += error->is_named ? ":{" : ":[";
  for (std::size_t i = 0; i < error->fields.size(); ++i) {
    if (i > 0) out.push_back(',');
    if (error->is_named) {
      quote(out, error->fields[i].name);
      out.push_back(':');
    }
    encode(out, (*error->fields[i].type)(), told.at(i + 1));
  }
  out += error->is_named ? "}}" : "]}";
}

void encode_entry(std::string& out, const Journal& journal, const Data& step, const Data& entry) {
  out += "{\"step\":";
  encode(out, step_type(), step);
  const Data& of = entry.values().at(0);
  if (entry.variant() + 1 == journal.sites.size()) {
    out += ",\"began\":";
    encode(out, time_type(), of);
  } else {
    const auto& site = journal.sites.at(entry.variant());
    if (site.name.empty()) throw Full{};
    out += ",\"site\":";
    quote(out, site.name);
    if (of.variant() == 0) {
      out += ",\"ok\":";
      encode(out, (*site.gives)(), of.values().at(0));
    } else {
      out += ",\"fails\":";
      encode_failure(out, journal, of.values().at(0));
    }
  }
  out.push_back('}');
}

Data decode_failure(const Journal& journal, const Json& json) {
  if (json.kind == Json::Kind::String) {
    // Data that is missing is no error without any.
    if (error_of(journal, json.string) != nullptr) throw Unfit{};
    return Data::items({Data{json.string}});
  }
  if (json.kind != Json::Kind::Object || json.entries.size() != 1) throw Unfit{};
  const auto& [name, held] = json.entries.front();
  const ErrorData* error = error_of(journal, name);
  if (error == nullptr) throw Unfit{};
  const bool is_named = held.kind == Json::Kind::Object;
  if (is_named != error->is_named || (!is_named && held.kind != Json::Kind::Array)) throw Unfit{};
  if ((is_named ? held.entries.size() : held.items.size()) != error->fields.size()) throw Unfit{};
  std::vector<Data> told{Data{name}};
  for (std::size_t i = 0; i < error->fields.size(); ++i) {
    const Json* value = is_named ? held.get(error->fields[i].name) : &held.items[i];
    if (value == nullptr) throw Unfit{};
    told.push_back(decode((*error->fields[i].type)(), *value));
  }
  return Data::items(std::move(told));
}

Data decode_entry(const Journal& journal, const Json& json) {
  if (const Json* began = json.get("began"); began != nullptr && json.entries.size() == 2) {
    return Data::fields(journal.sites.size() - 1, {decode(time_type(), *began)});
  }
  const Json* name = json.get("site");
  if (json.entries.size() != 3 || name == nullptr || name->kind != Json::Kind::String || name->string.empty()) {
    throw Unfit{};
  }
  const auto site = std::ranges::find(journal.sites, name->string, &Journal::Site::name);
  if (site == journal.sites.end()) throw Unfit{};
  const auto at = static_cast<std::size_t>(site - journal.sites.begin());
  if (const Json* value = json.get("ok")) {
    return Data::fields(at, {Data::fields(0, {decode((*site->gives)(), *value)})});
  }
  if (const Json* failure = json.get("fails")) {
    return Data::fields(at, {Data::fields(1, {decode_failure(journal, *failure)})});
  }
  throw Unfit{};
}

}  // namespace

const Type& step_type() {
  static const Type type{.kind = Kind::List, .args = {&int_type}};
  return type;
}

void encode_journal(std::string& out, const Journal& journal, const Data& data) {
  out.push_back('[');
  bool is_first = true;
  for (const auto& [step, entry] : data.entries()) {
    if (!is_first) out.push_back(',');
    is_first = false;
    encode_entry(out, journal, step, entry);
  }
  out.push_back(']');
}

Data decode_journal(const Journal& journal, const Json& json) {
  if (json.kind != Json::Kind::Array) throw Unfit{};
  std::vector<std::pair<Data, Data>> entries;
  std::vector<std::string> steps;
  for (const Json& item : json.items) {
    const Json* step = item.kind == Json::Kind::Object ? item.get("step") : nullptr;
    if (step == nullptr) throw Unfit{};
    entries.emplace_back(decode(step_type(), *step), decode_entry(journal, item));
    encode(steps.emplace_back(), step_type(), entries.back().first);
  }
  std::ranges::sort(steps);
  if (std::ranges::adjacent_find(steps) != steps.end()) throw Unfit{};
  return Data::entries(std::move(entries));
}

}  // namespace lib::cli
