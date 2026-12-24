// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store of an app in which something waits.
#include "lib/cli/waits/form.hpp"

#include <algorithm>
#include <array>
#include <string_view>
#include <vector>

#include "lib/cli/codec.hpp"
#include "lib/cli/json.hpp"
#include "rt/text.hpp"

namespace lib::cli::waits {

namespace {

using rt::Data;
using rt::meta::Kind;
using rt::meta::Type;

// The states of the kernel that move with the time: how late it is, when each timer is due next, and the count.
constexpr std::array<std::string_view, 3> kMoving{"now", "due_next", "counters"};

const Type& int_type() {
  static const Type type{.kind = Kind::Int};
  return type;
}
const Type& text_type() {
  static const Type type{.kind = Kind::Text};
  return type;
}
const Type& lines_type() {
  static const Type type{.kind = Kind::List, .args = {&text_type}};
  return type;
}
// The hash of what a pass evaluates by itself, and the first run that began with it.
const Type& begun_type() {
  static const Type type{.kind = Kind::Tuple, .args = {&text_type, &int_type}};
  return type;
}

// A run of another version of the program lives.
struct OtherVersion {
  std::string why;
};

// The field of a record.
const Data& field(const Type& type, const Data& record, std::string_view name) {
  const auto found = std::ranges::find(type.fields, name, &rt::meta::Field::name);
  return record.values().at(static_cast<std::size_t>(found - type.fields.begin()));
}
const Type& type_of(const Type& type, std::string_view name) {
  return (*std::ranges::find(type.fields, name, &rt::meta::Field::name)->type)();
}

std::size_t place_of(const rt::meta::Waits& waits, std::string_view key) {
  const auto found = std::ranges::find(waits.states, key, &rt::meta::State::key);
  return static_cast<std::size_t>(found - waits.states.begin());
}

// The first run of a task that lives, and the hash of what a pass over it evaluates by itself.
struct Living {
  std::string task;
  std::string body;
  rt::Int number;
  friend bool operator==(const Living&, const Living&) = default;
};

// By task, in the order of the program: only a run that lives needs the body it began with.
std::vector<Living> living(const rt::meta::Waits& waits, const Data& kernel) {
  std::vector<Living> all;
  for (const auto& task : waits.tasks) {
    const std::size_t at = place_of(waits, task.runs);
    const Type& run = (*(*waits.states.at(at).type)().args.at(1))();
    const Type& end = type_of(run, "end");
    std::optional<rt::Int> first;
    for (const auto& [key, record] : kernel.values().at(at).entries()) {
      if (end.variants.at(field(run, record, "end").variant()).name != "Live") continue;
      const rt::Int number = field(run, record, "number").integer();
      first = first ? std::min(*first, number) : number;
    }
    if (first) all.push_back({task.qualified, task.body, *first});
  }
  return all;
}

// `{"parcels.bring":["9f3c0a71d25be846",3]}`.
std::vector<Living> begun(const Json* code) {
  std::vector<Living> all;
  if (code == nullptr) return all;
  if (code->kind != Json::Kind::Object) throw Unfit{};
  for (const auto& [task, of] : code->entries) {
    const Data run = decode(begun_type(), of);
    all.push_back({task, run.items().at(0).text(), run.items().at(1).integer()});
  }
  return all;
}

std::string write(const App& app, Held& held, const std::vector<std::size_t>& which) {
  const Data kernel = app.waits.kernel(held.machine);
  std::string out;
  encode_states(out, app.manifest.states, layout(app.manifest.states), app.manifest.world(held.machine));
  out += ",\"kernel\":{";
  if (!app.waits.tasks.empty()) {
    out += "\"code\":{";
    bool is_first = true;
    for (const auto& run : living(app.waits, kernel)) {
      if (!is_first) out.push_back(',');
      is_first = false;
      quote(out, run.task);
      out.push_back(':');
      encode(out, begun_type(), Data::items({Data{run.body}, Data{run.number}}));
    }
    out += "},";
  }
  out += "\"lines\":";
  encode(out, lines_type(), Data::items({held.lines.begin(), held.lines.end()}));
  encode_states(out, app.waits.states, which, kernel);
  out.push_back('}');
  return document(out);
}

void read(const App& app, Held& held, const Json& json) {
  expect_version(json);
  const Json* kernel = json.get("kernel");
  if (kernel == nullptr) throw OtherStates{"no state \"kernel\""};
  if (kernel->kind != Json::Kind::Object) throw Unfit{};
  // Before any state: the other version may have others.
  const auto runs = begun(kernel->get("code"));
  for (const auto& run : runs) {
    const bool is_ours = std::ranges::any_of(
        app.waits.tasks, [&](const auto& task) { return task.qualified == run.task && task.body == run.body; });
    if (!is_ours) {
      throw OtherVersion{"run " + rt::to_string(run.number) + " of \"" + run.task +
                         "\" was begun by another version of this program, which can finish it"};
    }
  }
  const Json* said = kernel->get("lines");
  if (said == nullptr) throw Unfit{};
  std::vector<std::string_view> own{"lines"};
  if (!app.waits.tasks.empty()) own.emplace_back("code");
  expect_states(app.manifest.states, json, {"version", "kernel"});
  expect_states(app.waits.states, *kernel, own);
  const Data states = decode_states(app.manifest.states, json);
  const Data waiting = decode_states(app.waits.states, *kernel);
  const auto live = living(app.waits, waiting);
  const auto is_begun = [&](const Living& run) {
    return std::ranges::find(runs, run) != runs.end();
  };
  if (runs.size() != live.size() || !std::ranges::all_of(live, is_begun)) throw Unfit{};
  app.manifest.set_world(held.machine, states);
  app.waits.set_kernel(held.machine, waiting);
  if (!app.manifest.lawful(held.machine)) throw Unfit{};
  const Data kept = decode(lines_type(), *said);
  for (const Data& line : kept.items()) held.lines.push_back(line.text());
  held.begins = false;
}

}  // namespace

std::string dump(const App& app, Held& held) {
  try {
    return write(app, held, layout(app.waits.states));
  } catch (const Full&) {
    throw Ended{store_failure(StoreError::Full, *app.path)};
  }
}

std::optional<std::string> beside(const App& app, Held& held) {
  auto resting = layout(app.waits.states);
  std::erase_if(resting, [&](std::size_t i) { return std::ranges::contains(kMoving, app.waits.states[i].key); });
  try {
    std::string all = write(app, held, resting);
    if (const std::size_t at = place_of(app.waits, "counters"); at < app.waits.states.size()) {
      const Data counters = app.waits.kernel(held.machine).values().at(at);
      const Type& type = (*app.waits.states[at].type)();
      for (const auto& f : type.fields) {
        if (f.name != "commits") all += rt::to_string(field(type, counters, f.name).integer()) + " ";
      }
    }
    return all;
  } catch (const Full&) {
    return std::nullopt;
  }
}

void load(const App& app, Held& held, const std::string& bytes) {
  const std::string& path = *app.path;
  const auto json = rt::unicode::is_well_formed(bytes) ? read_json(bytes) : std::nullopt;
  try {
    if (json) return read(app, held, *json);
  } catch (const OtherStates& other) {
    throw Ended{failure("store " + path + ": unreadable: " + other.why, kStore)};
  } catch (const OtherVersion& other) {
    throw Ended{failure("store " + path + ": " + other.why, kStore)};
  } catch (const Unfit&) {
  } catch (const rt::Failure&) {
  } catch (const rt::Stop&) {
  }
  throw Ended{store_failure(StoreError::Unreadable, path)};
}

}  // namespace lib::cli::waits
