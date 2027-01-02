// The `cli` library's runtime for C++ (libs/cli/real/cpp): commands from the manifest. Each rule with
// trigger `cli("name")` is a command; its parameters become arguments:
//   a parameter without a default: a positional argument `<name>`
//   `Bool` with a default: a switch `--name`
//   `Option[T]` or any other type with a default: `--name <value>`, at most once
//   `Set[T]` with a default: `--name <value>`, repeatable; repeats collapse
//   a sum without data: its variant names in lower case
// A value is parsed by its shape, then checked against its declared type: outside it is a usage error.
#ifndef LIB_CLI_ARGS_HPP
#define LIB_CLI_ARGS_HPP

#include <optional>
#include <string>
#include <string_view>
#include <variant>
#include <vector>

#include "rt/meta.hpp"

namespace lib::cli {

enum class Shape { Positional, Switch, Once, Repeat };

struct Param {
  std::string name;
  Shape shape = Shape::Positional;
  // The type one argument is parsed as: the parameter's, an Option's payload, a Set's element. Null for a switch.
  rt::meta::TypeRef type = nullptr;
  // An Option flag: a parsed value is Some(value).
  bool some = false;
  // This parameter's part of the command's `--help` line.
  std::string usage;
  // What a word that is none of the type is told: `Price, such as 2.50EUR`.
  std::string wanted = {};
};

struct Command {
  std::string name;
  const rt::meta::Callable* rule = nullptr;
  std::vector<Param> params;
  // A parameter has a label, so a word that is wrong is told by its place: it may be the value of that one.
  bool hides = false;
};

// Every rule that the app names with a `cli` trigger, in its order. One that only another rule calls is no command.
std::vector<Command> commands(const rt::meta::App& app);

// `own` are the commands that no rule of the program is.
std::string help_text(const std::string& bin, const std::vector<Command>& commands,
                      const std::vector<std::string>& own = {});

struct Help {
  bool to_stdout = false;
};
struct Usage {
  std::string message;
};
// The rule's arguments; nothing for one that takes its default.
struct Call {
  const Command* command = nullptr;
  rt::meta::Args values;
};
using Parsed = std::variant<Help, Usage, Call>;

// The parsing order of the cli vocabulary: the first problem from the left is the one reported.
Parsed parse(const std::vector<Command>& commands, const std::vector<std::string_view>& args);

// One argument as a value of a declared type, or nothing when it is not one.
std::optional<rt::Data> parse_value(const rt::meta::Type& type, std::string_view text);

}  // namespace lib::cli

#endif  // LIB_CLI_ARGS_HPP
