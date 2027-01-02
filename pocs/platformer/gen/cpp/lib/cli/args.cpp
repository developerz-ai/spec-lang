// The `cli` library's runtime for C++ (libs/cli/real/cpp): commands from the manifest.
#include "lib/cli/args.hpp"

#include <algorithm>
#include <map>

#include "rt/text.hpp"

namespace lib::cli {

namespace {

using rt::meta::Kind;

bool is_enum(const rt::meta::Type& type) {
  return type.kind == Kind::Sum && std::ranges::all_of(type.variants, [](const auto& v) { return v.fields.empty(); });
}

// The word of each variant of such a sum: its name in lower case, or the name itself where two are the same in lower case.
std::vector<std::string> words(const rt::meta::Type& type) {
  std::vector<std::string> out;
  std::map<std::string, int> spelt;
  for (const auto& v : type.variants) ++spelt[out.emplace_back(v.lowered())];
  for (std::size_t i = 0; i < out.size(); ++i) {
    if (spelt[out[i]] > 1) out[i] = type.variants[i].name;
  }
  return out;
}

std::string joined(const std::vector<std::string>& words, std::string_view between) {
  std::string out;
  for (const std::string& word : words) out += (out.empty() ? "" : std::string{between}) + word;
  return out;
}

// Whether the word is of the type. A claim that stops says no.
bool is_taken(const rt::meta::Type& type, const std::string& word) {
  try {
    return parse_value(type, word).has_value();
  } catch (const rt::Stop&) {
    return false;
  }
}

// What `--help` shows after a flag of this type: the words of a sum without data that are of it, else its name.
std::string hint(const rt::meta::Type& type) {
  std::vector<std::string> all = is_enum(type) ? words(type) : std::vector<std::string>{};
  std::erase_if(all, [&](const std::string& word) { return !is_taken(type, word); });
  return all.empty() ? "<" + type.lowered() + ">" : joined(all, "|");
}

// An optional minus and ASCII digits, of any length the runtime's Int holds.
std::optional<rt::Int> parse_int(std::string_view text) {
  const bool negative = text.starts_with('-');
  const std::string_view digits = text.substr(negative ? 1 : 0);
  if (digits.empty() || !std::ranges::all_of(digits, [](char c) { return c >= '0' && c <= '9'; })) return std::nullopt;
  try {
    rt::Int n;
    for (const char c : digits) n = n * rt::Int{10} - rt::Int{c - '0'};
    return negative ? n : -n;
  } catch (const rt::Stop&) {
    return std::nullopt;
  }
}

Param param_of(const rt::meta::Param& p) {
  const rt::meta::Type& type = (*p.type)();
  if (!p.has_default) return {p.name, Shape::Positional, p.type, false, "<" + p.name + ">"};
  if (type.kind == Kind::Bool) return {p.name, Shape::Switch, nullptr, false, "[--" + p.name + "]"};
  if (type.kind == Kind::Set) {
    return {p.name, Shape::Repeat, type.args.at(0), false, "[--" + p.name + " " + hint((*type.args.at(0))()) + "]..."};
  }
  const bool some = type.kind == Kind::Option;
  const rt::meta::TypeRef one = some ? type.args.at(0) : p.type;
  return {p.name, Shape::Once, one, some, "[--" + p.name + " " + hint((*one)()) + "]"};
}

// The order of a set's items, of what a word can be: numbers by value, text by code point, a sum as it is declared.
bool before(const rt::Data& a, const rt::Data& b) {
  if (a.is_int()) return a.integer() < b.integer();
  if (a.is_bool()) return a.boolean() < b.boolean();
  if (a.is_text()) return a.text() < b.text();
  return a.variant() < b.variant();
}

Usage usage(std::string message) {
  return Usage{std::move(message)};
}

std::string quoted(std::string_view text) {
  return "\"" + std::string{text} + "\"";
}

Parsed parse_args(const Command& command, const std::vector<std::string_view>& args) {
  const auto& params = command.params;
  rt::meta::Args values(params.size());
  std::vector<std::vector<rt::Data>> repeated(params.size());
  std::vector<bool> seen(params.size(), false);
  std::vector<std::size_t> positionals;
  for (std::size_t i = 0; i < params.size(); ++i) {
    if (params[i].shape == Shape::Positional) positionals.push_back(i);
  }
  std::size_t filled = 0;
  bool flags_ended = false;

  for (std::size_t i = 1; i < args.size(); ++i) {
    const std::string_view arg = args[i];
    // The command is the first argument.
    const auto at_place = [i](std::string_view what) {
      return "argument " + std::to_string(i + 1) + ": " + std::string{what};
    };
    if (!flags_ended && arg == "--") {
      flags_ended = true;
      continue;
    }
    if (!flags_ended && arg.starts_with("--")) {
      const auto found = std::ranges::find_if(
          params, [&](const Param& p) { return p.shape != Shape::Positional && p.name == arg.substr(2); });
      if (found == params.end())
        return usage(command.hides ? at_place("unknown flag") : "unknown flag " + std::string{arg});
      const auto at = static_cast<std::size_t>(found - params.begin());
      const Param& p = *found;
      if (p.shape == Shape::Switch) {
        if (seen[at]) return usage(std::string{arg} + " given twice");
        values[at] = rt::Data{true};
      } else {
        // A value flag takes the next argument, whatever it is.
        if (i + 1 == args.size()) return usage(std::string{arg} + " needs a value");
        const std::string_view text = args[++i];
        if (p.shape == Shape::Once && seen[at]) return usage(std::string{arg} + " given twice");
        auto value = parse_value((*p.type)(), text);
        if (!value) return usage(std::string{arg} + ": not a " + p.wanted);
        if (p.shape == Shape::Repeat) {
          auto& items = repeated[at];
          const auto [first, last] = std::ranges::equal_range(items, *value, before);
          if (first == last) items.insert(first, std::move(*value));
          values[at] = rt::Data::items(items);
        } else {
          values[at] = p.some ? rt::Data::some(std::move(*value)) : std::move(*value);
        }
      }
      seen[at] = true;
      continue;
    }
    if (filled == positionals.size()) {
      return usage(command.hides ? at_place("unexpected") : "unexpected argument " + quoted(arg));
    }
    const std::size_t at = positionals[filled];
    auto value = parse_value((*params[at].type)(), arg);
    if (!value) return usage("<" + params[at].name + ">: not a " + params[at].wanted);
    values[at] = std::move(*value);
    ++filled;
  }
  if (filled < positionals.size()) return usage("missing <" + params[positionals[filled]].name + ">");

  return Call{&command, std::move(values)};
}

}  // namespace

std::optional<rt::Data> parse_value(const rt::meta::Type& type, std::string_view text) {
  std::optional<rt::Data> value;
  if (type.read != nullptr) {
    value = type.read(text);
  } else if (is_enum(type)) {
    const auto named = std::ranges::find(type.variants, text, [](const auto& v) { return std::string_view{v.name}; });
    const std::vector<std::string> all = words(type);
    const auto at =
        named != type.variants.end() ? named - type.variants.begin() : std::ranges::find(all, text) - all.begin();
    if (at < std::ssize(all)) value = rt::Data::fields(static_cast<std::size_t>(at), {});
  } else if (type.kind == Kind::Int) {
    if (const auto n = parse_int(text)) value = rt::Data{*n};
  } else if (type.kind == Kind::Bool) {
    if (text == "true" || text == "false") value = rt::Data{text == "true"};
  } else if (type.kind == Kind::Text) {
    if (rt::unicode::is_well_formed(text)) value = rt::Data{rt::Text{text}};
  }
  if (!value) return std::nullopt;
  try {
    if (type.conforms && !type.conforms(*value)) return std::nullopt;
  } catch (const rt::Failure&) {
    return std::nullopt;
  }
  return value;
}

std::vector<Command> commands(const rt::meta::App& app) {
  std::vector<Command> out;
  const auto named = std::ranges::find(app.params, "rules", [](const auto& param) { return param.first; });
  if (named == app.params.end()) return out;
  for (const std::string& name_of_rule : named->second) {
    const rt::meta::Callable* found = app.find(name_of_rule);
    if (found == nullptr) continue;
    const rt::meta::Callable& rule = *found;
    const rt::meta::Note* trigger = rule.trigger("cli", "cli");
    const rt::meta::NoteValue* name = trigger == nullptr ? nullptr : trigger->arg("command");
    if (name == nullptr || name->kind != rt::meta::NoteValue::Kind::Text) continue;
    Command command{name->text, &rule, {}};
    for (const rt::meta::Param& p : rule.params) {
      command.params.push_back(param_of(p));
      command.params.back().wanted = app.wanted.at(rule.qualified).at(p.name);
      command.hides = command.hides || app.hidden.has(rule.qualified, p.name);
    }
    out.push_back(std::move(command));
  }
  return out;
}

std::string help_text(const std::string& bin, const std::vector<Command>& commands,
                      const std::vector<std::string>& own) {
  std::string out = "usage: " + bin + " <command> [args]\n\ncommands:\n";
  for (const Command& c : commands) {
    out += "  " + c.name;
    for (const Param& p : c.params) out += " " + p.usage;
    out += "\n";
  }
  for (const auto& name : own) out += "  " + name + "\n";
  return out;
}

Parsed parse(const std::vector<Command>& commands, const std::vector<std::string_view>& args) {
  if (args.empty()) return Help{false};
  for (const std::string_view a : args) {
    if (a == "--") break;
    if (a == "--help" || a == "-h") return Help{true};
  }
  const auto command = std::ranges::find_if(commands, [&](const Command& c) { return c.name == args[0]; });
  if (command == commands.end()) {
    // Whoever leaves the command out says a value first.
    const bool hides = std::ranges::any_of(commands, &Command::hides);
    return usage(hides ? "argument 1: unknown command" : "unknown command " + quoted(args[0]));
  }
  return parse_args(*command, args);
}

}  // namespace lib::cli
