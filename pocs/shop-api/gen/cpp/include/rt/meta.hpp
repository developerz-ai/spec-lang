// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// An app as data: its notes, its rules with their parameters and triggers, its states, and a way to call
// each rule with values a library parsed. The generated manifest fills these in; a library's runtime reads
// them and never names a program.
#ifndef RT_META_HPP
#define RT_META_HPP

#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "rt/data.hpp"

namespace program {
struct Machine;
}  // namespace program

namespace rt {
class Waiting;
}  // namespace rt

namespace rt::meta {

struct Type;
// A description, by the function that gives it: two declared types are the same when their functions are.
using TypeRef = const Type& (*)();

// A Time is the Int of its nanoseconds. Opaque: what a step of a task gave, which only the journal of a run has.
enum class Kind { Unit, Bool, Int, Text, Time, Option, List, Set, Map, Tuple, Record, Sum, Opaque };

struct Field {
  std::string name;
  TypeRef type;
};

struct Variant {
  std::string name;
  std::vector<Field> fields;
};

// A declared type: its shape, its name when it has one (`TaskNo`, `Task`), and whether a value of the
// shape conforms to it (ranges and claims).
struct Type {
  Kind kind = Kind::Unit;
  std::string name = {};
  // As whoever has to send a value of it reads it, its names taken apart: `Text[1..=20]`.
  std::string wanted = {};
  // Option, List, Set: the item; Map: key and value; Tuple: each item.
  std::vector<TypeRef> args = {};
  // Record.
  std::vector<Field> fields = {};
  // Sum.
  std::vector<Variant> variants = {};
  // Unset: every value of the shape conforms.
  // The value that a word is, of a type that a shell has as in a literal without its frame: `90s`, `2026-12-23`.
  std::optional<Data> (*read)(std::string_view) = nullptr;
  std::function<bool(const Data&)> conforms = {};

  // The name a message uses: the declared one, or the shape's.
  std::string shown() const;
};

struct NoteArg;

// The value of a note's argument: `"todo"`, `60Hz`, `file(".todo.json")`.
struct NoteValue {
  enum class Kind { Int, Text, Quantity, Variant } kind = Kind::Int;
  Int number = {};
  // The text, the unit, or the variant's name.
  std::string text = {};
  // A list of what holds a NoteValue again: no default is written, since not every compiler makes one of an open type.
  std::vector<NoteArg> args;

  static NoteValue of_int(Int number);
  static NoteValue of_text(std::string text);
  static NoteValue of_quantity(Int number, std::string unit);
  static NoteValue of_variant(std::string name, std::vector<NoteArg> args);

  const NoteValue* arg(std::string_view param) const;
};

struct NoteArg {
  std::string param;
  NoteValue value;
};

// A library's note or trigger with its arguments by parameter name: `bin("todo")`, `cli("add")`.
struct Note {
  std::string library;
  std::string name;
  std::vector<NoteArg> args = {};
  const NoteValue* arg(std::string_view param) const;
};

struct Param {
  std::string name;
  TypeRef type;
  bool has_default = false;
  // The default's value, when it reads no other parameter.
  std::optional<Data> fallback = {};
};

// A rule or a `fn` a library may call with values of its parameters' types, in order.
struct Callable {
  std::string qualified;
  std::string name;
  // Its `@why`, or empty.
  std::string why = {};
  // `foreign <lang> "<library>#<symbol>"`: the library and the symbol; empty for a body of the program's own.
  std::string foreign_library = {};
  std::string foreign_symbol = {};
  bool rule = false;
  // A call can write a state, itself or through what it calls; false: it only reads.
  bool writes = false;
  std::vector<Note> triggers = {};
  std::vector<Param> params = {};
  TypeRef result = nullptr;
  std::function<Data(program::Machine&, const std::vector<Data>&)> call = {};

  const Note* trigger(std::string_view library, std::string_view name) const;
};

struct State {
  std::string qualified;
  // Its name in a store.
  std::string key;
  TypeRef type;
};

// An error that says more than its name.
struct ErrorInfo {
  std::string name;
  // The constant `status` of the kind that declares it.
  std::optional<int> status;
  // What `fail` gives it, in order, and the schema of an object with that.
  std::vector<Field> fields;
  std::string schema;
  // Those values of a failure with this name.
  std::vector<Data> (*data)(const Failure&);
};

// A rule or a `fn` for whoever may call it: the names of the errors that a call can end with, and the schemas of its
// parameters and of what it gives.
struct Asked {
  std::string qualified;
  std::vector<std::string> fails;
  std::vector<std::string> params;
  std::string result;
};

// What somebody outside can be told of an app. A schema is a JSON Schema, written, of what a store writes.
struct Answers {
  std::vector<ErrorInfo> errors;
  std::vector<Asked> calls;
  // One object of those that others refer to, `#/components/schemas/Order`.
  std::string schemas;
};

// One `app`.
struct App {
  std::string name;
  std::string qualified;
  std::string module;
  std::string target;
  // The library whose app shape it has; empty for `rules: [...]`.
  std::string shape;
  std::vector<Note> notes;
  // `rules: [...]`, then the shape's parameters: each names declarations.
  std::vector<std::pair<std::string, std::vector<std::string>>> params;
  // Every rule the named declarations reach.
  std::vector<Callable> rules;
  // Every public `fn` of plain data.
  std::vector<Callable> fns;
  // The states it stores between its runs, in declared order.
  std::vector<State> states;
  // Those states of the world as a record, in their order, and back.
  std::function<Data(const program::Machine&)> world;
  std::function<void(program::Machine&, const Data&)> set_world;
  // Whether the machine's world meets every law that binds a stored one.
  std::function<bool(const program::Machine&)> lawful;
  // For a library that answers whoever asks from outside.
  std::optional<Answers> answers = {};

  const Note* note(std::string_view library, std::string_view name) const;
  // A rule or a fn by its qualified name.
  const Callable* find(std::string_view qualified) const;
  // The one declaration an app parameter names (`tick: world.step`).
  const Callable* named(std::string_view param) const;
};

// A task of the program: a run finishes on the body it began with.
struct Task {
  std::string qualified;
  // The hash of what a pass over a run evaluates by itself.
  std::string body;
  // The state that has its runs, by its key.
  std::string runs;
};

// What of an app waits, and what its store keeps of that.
struct Waits {
  // What moves the machine's world on; unset where a program only keeps replies.
  std::function<Waiting&(program::Machine&)> live = {};
  // Whatever is in the world is where it is since now.
  std::function<void(program::Machine&)> settle = {};
  // Something can fall due.
  bool falls = false;
  std::vector<Task> tasks = {};
  // The states of the module `kernel`, each by its name; and all of them as a record, in their order, and back.
  std::vector<State> states = {};
  std::function<Data(const program::Machine&)> kernel = {};
  std::function<void(program::Machine&, const Data&)> set_kernel = {};
};

}  // namespace rt::meta

#endif  // RT_META_HPP
