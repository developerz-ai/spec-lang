// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store of an app in which something waits.
#include "lib/cli/waits/form.hpp"

#include <algorithm>
#include <array>
#include <string_view>
#include <vector>

#include "lib/cli/codec.hpp"
#include "lib/cli/journal.hpp"
#include "lib/cli/json.hpp"
#include "rt/task.hpp"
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

// The task and the number of a run.
const Type& run_type() {
  return begun_type();
}
const Type& maker_type() {
  static const Type type{.kind = Kind::Option, .args = {&int_type}};
  return type;
}

// The first run of a task that lives, and the hash of what a pass over it evaluates by itself.
struct Living {
  std::string task;
  std::string body;
  rt::Int number;
  friend bool operator==(const Living&, const Living&) = default;
};

// The numbers of the runs of a task that live.
std::vector<rt::Int> lives(const rt::meta::Waits& waits, const rt::meta::Task& task, const Data& kernel) {
  const std::size_t at = place_of(waits, task.runs);
  const Type& run = (*(*waits.states.at(at).type)().args.at(1))();
  const Type& end = type_of(run, "end");
  std::vector<rt::Int> all;
  for (const auto& [key, record] : kernel.values().at(at).entries()) {
    if (end.variants.at(field(run, record, "end").variant()).name != "Live") continue;
    all.push_back(field(run, record, "number").integer());
  }
  return all;
}

// By task, in the order of the program: only a run that lives needs the body it began with.
std::vector<Living> living(const rt::meta::Waits& waits, const Data& kernel) {
  std::vector<Living> all;
  for (const auto& task : waits.tasks) {
    const auto numbers = lives(waits, task, kernel);
    if (!numbers.empty()) all.push_back({task.qualified, task.body, *std::ranges::min_element(numbers)});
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

// `{"run":["parcels.bring",4],"step":[1],"call":"http.call","args":{"url":"/"},"by":null}`.
void write_call(std::string& out, const rt::meta::Waits& waits, const rt::Outgoing& call) {
  const auto& ask = *std::ranges::find(waits.asks, call.name, &rt::meta::Ask::name);
  const auto& task = *std::ranges::find(waits.tasks, call.run.task, &rt::meta::Task::number);
  out += "{\"run\":";
  encode(out, run_type(), Data::items({Data{task.qualified}, Data{call.run.number}}));
  out += ",\"step\":";
  encode(out, step_type(), rt::to_data(call.step));
  out += ",\"call\":";
  quote(out, call.name);
  out += ",\"args\":{";
  const auto args = ask.data_of(call.args);
  for (std::size_t i = 0; i < args.size(); ++i) {
    if (i > 0) out.push_back(',');
    quote(out, ask.params[i].name);
    out.push_back(':');
    encode(out, (*ask.params[i].type)(), args[i]);
  }
  out += "},\"by\":";
  encode(out, maker_type(), call.by ? Data::some(Data{*call.by}) : Data::none());
  out.push_back('}');
}

const Json& part(const Json& object, std::string_view key) {
  const Json* found = object.get(key);
  if (found == nullptr) throw Unfit{};
  return *found;
}

rt::Outgoing read_call(const rt::meta::Waits& waits, const Json& json) {
  if (json.kind != Json::Kind::Object || json.entries.size() != 5) throw Unfit{};
  const Data run = decode(run_type(), part(json, "run"));
  const auto task = std::ranges::find(waits.tasks, run.items().at(0).text(), &rt::meta::Task::qualified);
  const std::string name = decode(text_type(), part(json, "call")).text();
  const auto ask = std::ranges::find(waits.asks, name, &rt::meta::Ask::name);
  const Json& given = part(json, "args");
  if (task == waits.tasks.end() || ask == waits.asks.end() || given.kind != Json::Kind::Object) throw Unfit{};
  if (given.entries.size() != ask->params.size()) throw Unfit{};
  std::vector<Data> args;
  for (const auto& param : ask->params) args.push_back(decode((*param.type)(), part(given, param.name)));
  const Data by = decode(maker_type(), part(json, "by"));
  return {{task->number, run.items().at(1).integer()},
          rt::from<rt::List<rt::Int>>(decode(step_type(), part(json, "step"))),
          name,
          ask->args_of(args),
          by.is_none() ? std::nullopt : std::optional{by.some().integer()}};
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
  if (app.waits.asking) {
    out += "\"calls\":[";
    bool is_first = true;
    for (const auto& call : app.waits.asking(held.machine).outside.calls) {
      if (!is_first) out.push_back(',');
      is_first = false;
      write_call(out, app.waits, call);
    }
    out += "],";
  }
  out += "\"lines\":";
  encode(out, lines_type(), Data::items({held.lines.begin(), held.lines.end()}));
  encode_states(out, app.waits.states, which, kernel);
  out.push_back('}');
  return document(out);
}

void read(const App& app, Held& held, const Json& json) {
  if (!app.waits.live) {
    app.manifest.set_world(held.machine, decode_world(app.manifest, json));
    if (!app.manifest.lawful(held.machine)) throw Unfit{};
    held.begins = false;
    return;
  }
  expect_version(json);
  const Json* kernel = json.get("kernel");
  // The version that wrote it had nothing that waits: that begins now, as in a new store.
  if (kernel == nullptr) {
    app.manifest.set_world(held.machine, decode_world(app.manifest, json));
    if (!app.manifest.lawful(held.machine)) throw Unfit{};
    return;
  }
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
  if (app.waits.asking) own.emplace_back("calls");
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
  if (app.waits.asking) {
    const Json& calls = part(*kernel, "calls");
    if (calls.kind != Json::Kind::Array) throw Unfit{};
    auto& out = app.waits.asking(held.machine).outside.calls;
    for (const Json& call : calls.items) {
      out.push_back(read_call(app.waits, call));
      const auto& of = *std::ranges::find(app.waits.tasks, out.back().run.task, &rt::meta::Task::number);
      if (!std::ranges::contains(lives(app.waits, of, waiting), out.back().run.number)) throw Unfit{};
    }
  }
  held.begins = false;
}

}  // namespace

std::string dump(const App& app, Held& held) {
  try {
    if (!app.waits.live) return encode_world(app.manifest, app.manifest.world(held.machine));
    return write(app, held, layout(app.waits.states));
  } catch (const Full&) {
    throw Unstored{StoreError::Full};
  }
}

std::optional<std::string> beside(const App& app, Held& held) {
  if (!app.waits.live) {
    try {
      return encode_world(app.manifest, app.manifest.world(held.machine));
    } catch (const Full&) {
      return std::nullopt;
    }
  }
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
  try {
    if (rt::unicode::is_well_formed(bytes)) {
      if (const auto json = read_json(bytes)) return read(app, held, *json);
    }
  } catch (const OtherStates& other) {
    throw Ended{failure("store " + path + ": unreadable: " + other.why, kStore)};
  } catch (const OtherVersion& other) {
    throw Ended{failure("store " + path + ": " + other.why, kStore)};
  } catch (const Unfit&) {
  } catch (const rt::Failure&) {
  } catch (const rt::Stop&) {
  }
  throw Unstored{StoreError::Unreadable};
}

}  // namespace lib::cli::waits
