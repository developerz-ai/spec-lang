// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// An app as data: its notes, its rules with their parameters and triggers, its states, and a way to call
// each rule with values a library parsed. The generated manifest fills these in; a library's runtime reads
// them and never names a program.
#ifndef RT_META_HPP
#define RT_META_HPP

#include <functional>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "rt/data.hpp"

namespace program {
struct Machine;
}  // namespace program

namespace rt {
class Tasks;
class Waiting;
}  // namespace rt

namespace rt::meta {

struct Type;
// A description, by the function that gives it: two declared types are the same when their functions are.
using TypeRef = const Type& (*)();

// A Time is the Int of its nanoseconds. Journal: what the steps of a run gave, by their places: `Waits::journal`.
enum class Kind { Unit, Bool, Int, Text, Time, Option, List, Set, Map, Tuple, Record, Sum, Journal };

struct Field {
  std::string name;
  TypeRef type;
};

struct Variant {
  std::string name;
  std::vector<Field> fields;
  // The name in lower case where it is more than ASCII: the printer has the table of the other letters.
  std::string low = {};

  std::string lowered() const;
};

// The data of an error: by the names of a record's fields, or by places.
struct ErrorData {
  std::string name;
  bool is_named = false;
  std::vector<Field> fields = {};
};

// What the entries of a journal are read by.
struct Journal {
  // By the variant of an entry: `parcels.bring#2` and the type of what it gives; without a name where no store has one.
  struct Site {
    std::string name = {};
    TypeRef gives = nullptr;
  };
  std::vector<Site> sites;
  // The errors that have data.
  std::vector<ErrorData> errors;
};

// A declared type: its shape, its name when it has one (`TaskNo`, `Task`), and whether a value of the
// shape conforms to it (ranges and claims).
struct Type {
  Kind kind = Kind::Unit;
  std::string name = {};
  // As of a variant.
  std::string low = {};
  // As whoever has to send a value of it reads it, its names taken apart: `Text[1..=20]`.
  std::string wanted = {};
  // Option, List, Set: the item; Map: key and value; Tuple: each item.
  std::vector<TypeRef> args = {};
  // Record.
  std::vector<Field> fields = {};
  // Sum.
  std::vector<Variant> variants = {};
  // Journal.
  const Journal& (*journal)() = nullptr;
  // The value that a word is, of a type that a shell has as in a literal without its frame: `90s`, `2026-12-23`.
  std::optional<Data> (*read)(std::string_view) = nullptr;
  // Unset: every value of the shape conforms.
  std::function<bool(const Data&)> conforms = {};

  // The name a message uses: the declared one, or the shape's.
  std::string shown() const;
  std::string lowered() const;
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
};

// The arguments of a call in the order of the parameters, nothing where one takes its default.
using Args = std::vector<std::optional<Data>>;

// A rule or a `fn` a library may call with values of its parameters' types.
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
  std::function<Data(program::Machine&, const Args&)> call = {};

  const Note* trigger(std::string_view library, std::string_view name) const;
};

struct State {
  std::string qualified;
  // Its name in a store.
  std::string key;
  TypeRef type;
};

// What has a label, itself or in a part of it: a library writes it into the store and nowhere else.
struct Hidden {
  // A state that it stores.
  bool world = false;
  // Of a rule or a `fn`, by its whole name: the parameters, and `reply` for what it gives.
  std::map<std::string, std::vector<std::string>, std::less<>> calls = {};

  // Whether this parameter of it has one.
  bool has(std::string_view qualified, std::string_view name) const;
};

// An error that says more than its name.
struct ErrorInfo {
  std::string name;
  // The constant `status` of the kind that declares it.
  std::optional<int> status;
  // What `fail` gives it, in order, and the schema of an object with that.
  std::vector<Field> fields;
  std::string schema;
  // It has a sentence: `App::sentence`.
  bool says;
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
  // The file that somebody starts: `book-shelf`.
  std::string executable;
  // What the names of its environment variables begin with: `BOOK_SHELF`.
  std::string variables;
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
  Hidden hidden = {};
  // Of a rule that somebody calls by words, by its whole name: what is said of a wrong one for a parameter, and of the right
  // ones, `Price, such as 2.50EUR`.
  std::map<std::string, std::map<std::string, std::string>> wanted = {};
  // What the program has for whoever is refused so, made of the data of the error; empty where it has nothing to say.
  Text (*sentence)(const Failure&) = [](const Failure&) {
    return Text{};
  };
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
  // The sentence of a refusal. One that stops is none: the call was refused for a reason of its own, and that is told.
  std::optional<Text> sentence_of(const Failure& failure) const;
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
  // The number of its rule.
  int number;
};

// Which call to the outside it is: the same whenever this step of this run is asked again.
struct Key {
  // The task, the run's own key and the step: `parcels.bring/7/1.0.2`.
  std::string run;
  // The number of the store, drawn when it began: two stores may have a run of the same key.
  Int store;
};

// An operation that a library makes, `http.call`.
struct Ask {
  std::string name;
  std::vector<Param> params;
  TypeRef result;
  // The arguments and the reply as the program has them, and as data.
  std::vector<Data> (*data_of)(const std::vector<Dyn>& args);
  std::vector<Dyn> (*args_of)(const std::vector<Data>& data);
  Dyn (*reply_of)(const Data& data);
  // Makes it, given the name, the key and the arguments: the answer, or nothing where the call was lost. It may take its
  // time, and is called on a thread of its own.
  std::optional<Data> (*make)(std::string_view name, const Key& key, const std::vector<Data>& args);
};

// What of an app waits, and what its store keeps of that.
struct Waits {
  // What moves the machine's world on; unset where nothing waits and the app stays all the same.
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
  // What the tasks ask of the outside; with any, `asking` is the machine that has the calls.
  std::vector<Ask> asks = {};
  std::function<Tasks&(program::Machine&)> asking = {};
};

}  // namespace rt::meta

#endif  // RT_META_HPP
