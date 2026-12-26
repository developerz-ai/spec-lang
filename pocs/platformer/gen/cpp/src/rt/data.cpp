// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Data and the app manifest's lookups.
#include "rt/data.hpp"

#include <algorithm>
#include <cctype>

#include "rt/meta.hpp"

namespace rt {

void mismatch(const char* wanted) {
  throw Stop{"E-TYPE-MISMATCH", std::string{"a value of another shape where "} + wanted + " was expected"};
}

Data Data::some(Data value) {
  Some some;
  some.value.push_back(std::move(value));
  return Data{Held{std::move(some)}};
}

Data Data::entries(std::vector<std::pair<Data, Data>> entries) {
  return Data{Held{Entries{std::move(entries)}}};
}

bool Data::boolean() const {
  if (const auto* v = std::get_if<bool>(&held_)) return *v;
  mismatch("a Bool");
}
Int Data::integer() const {
  if (const auto* v = std::get_if<Int>(&held_)) return *v;
  mismatch("an Int");
}
const Text& Data::text() const {
  if (const auto* v = std::get_if<Text>(&held_)) return *v;
  mismatch("a Text");
}
const Data& Data::some() const {
  if (const auto* v = std::get_if<Some>(&held_); v != nullptr && v->value.size() == 1) return v->value.front();
  mismatch("Some");
}
const std::vector<Data>& Data::items() const {
  if (const auto* v = std::get_if<Items>(&held_)) return v->items;
  mismatch("a List, a Set or a tuple");
}
const std::vector<std::pair<Data, Data>>& Data::entries() const {
  if (const auto* v = std::get_if<Entries>(&held_)) return v->entries;
  mismatch("a Map");
}
std::size_t Data::variant() const {
  if (const auto* v = std::get_if<Fields>(&held_)) return v->variant;
  mismatch("a record or a variant");
}
const std::vector<Data>& Data::values() const {
  if (const auto* v = std::get_if<Fields>(&held_)) return v->values;
  mismatch("a record or a variant");
}

Data to_data(Unit) {
  return Data{unit};
}
Data to_data(bool value) {
  return Data{value};
}
Data to_data(Int value) {
  return Data{value};
}
Data to_data(const Text& value) {
  return Data{value};
}

void from_data(const Data&, Unit&) {}
void from_data(const Data& data, bool& value) {
  value = data.boolean();
}
void from_data(const Data& data, Int& value) {
  value = data.integer();
}
void from_data(const Data& data, Text& value) {
  value = data.text();
}

namespace meta {

namespace {
const NoteValue* arg_of(const std::vector<NoteArg>& args, std::string_view param) {
  const auto found = std::ranges::find(args, param, &NoteArg::param);
  return found == args.end() ? nullptr : &found->value;
}

std::string in_lower_case(std::string name) {
  std::ranges::transform(name, name.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
  return name;
}
}  // namespace

std::string Variant::lowered() const {
  return low.empty() ? in_lower_case(name) : low;
}

std::string Type::lowered() const {
  return low.empty() ? in_lower_case(shown()) : low;
}

std::string Type::shown() const {
  if (!name.empty()) return name;
  switch (kind) {
    case Kind::Unit:
      return "()";
    case Kind::Bool:
      return "Bool";
    case Kind::Int:
      return "Int";
    case Kind::Text:
      return "Text";
    case Kind::Time:
      return "Time";
    case Kind::Option:
      return "Option";
    case Kind::List:
      return "List";
    case Kind::Set:
      return "Set";
    case Kind::Map:
      return "Map";
    case Kind::Tuple:
      return "tuple";
    case Kind::Record:
      return "record";
    case Kind::Sum:
      return "sum";
    case Kind::Journal:
      return "what a step gave";
  }
  return "value";
}

NoteValue NoteValue::of_int(Int number) {
  NoteValue value;
  value.number = number;
  return value;
}
NoteValue NoteValue::of_text(std::string text) {
  NoteValue value;
  value.kind = Kind::Text;
  value.text = std::move(text);
  return value;
}
NoteValue NoteValue::of_quantity(Int number, std::string unit) {
  NoteValue value;
  value.kind = Kind::Quantity;
  value.number = number;
  value.text = std::move(unit);
  return value;
}
NoteValue NoteValue::of_variant(std::string name, std::vector<NoteArg> args) {
  NoteValue value;
  value.kind = Kind::Variant;
  value.text = std::move(name);
  value.args = std::move(args);
  return value;
}

const NoteValue* NoteValue::arg(std::string_view param) const {
  return arg_of(args, param);
}
const NoteValue* Note::arg(std::string_view param) const {
  return arg_of(args, param);
}

const Note* Callable::trigger(std::string_view library, std::string_view trigger_name) const {
  for (const Note& t : triggers) {
    if (t.library == library && t.name == trigger_name) return &t;
  }
  return nullptr;
}

const Note* App::note(std::string_view library, std::string_view note_name) const {
  for (const Note& n : notes) {
    if (n.library == library && n.name == note_name) return &n;
  }
  return nullptr;
}

bool Hidden::has(std::string_view qualified, std::string_view name) const {
  const auto of = calls.find(qualified);
  return of != calls.end() && std::ranges::find(of->second, name) != of->second.end();
}

std::optional<Text> App::sentence_of(const Failure& failure) const {
  try {
    Text said = sentence(failure);
    if (!said.empty()) return said;
  } catch (const Failure&) {
  } catch (const Stop&) {
  } catch (const Blocked&) {
  } catch (const std::exception&) {
  }
  return std::nullopt;
}

const Callable* App::find(std::string_view wanted) const {
  for (const Callable& c : rules) {
    if (c.qualified == wanted) return &c;
  }
  for (const Callable& c : fns) {
    if (c.qualified == wanted) return &c;
  }
  return nullptr;
}

const Callable* App::named(std::string_view param) const {
  for (const auto& [name, decls] : params) {
    if (name == param && decls.size() == 1) return find(decls.front());
  }
  return nullptr;
}

}  // namespace meta
}  // namespace rt
