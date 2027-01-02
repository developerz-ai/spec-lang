// The `cli` library's runtime for C++ (libs/cli/real/cpp): one run of an app. The arguments choose a rule;
// the store is locked from before the read until after the write, read strictly (its types, then the
// program's laws about a world alone) and replaced atomically when the rule changed it; the rule's lines
// are printed only after that.
#include <algorithm>
#include <optional>
#include <string>
#include <utility>

#include "lib/cli/args.hpp"
#include "lib/cli/codec.hpp"
#include "lib/cli/file.hpp"
#include "lib/cli/json.hpp"
#include "lib/cli/log.hpp"
#include "lib/cli/main.hpp"
#include "lib/cli/out.hpp"
#include "lib/cli/shell.hpp"
#include "program/machine.hpp"
#include "rt/text.hpp"

namespace lib::cli {

namespace {

// The stored bytes into the machine's world: nothing when they are one of the program, else what to report.
std::optional<Output> load(const rt::meta::App& app, program::Machine& machine, const std::string& bytes,
                           const std::string& path) {
  const Output unreadable = store_failure(StoreError::Unreadable, path);
  if (!rt::unicode::is_well_formed(bytes)) return unreadable;
  const auto json = read_json(bytes);
  if (!json) return unreadable;
  try {
    app.set_world(machine, decode_world(app, *json));
    return app.lawful(machine) ? std::nullopt : std::optional{unreadable};
  } catch (const OtherStates& other) {
    return failure("store " + path + ": unreadable: " + other.why, kStore);
  } catch (const OtherVersion& other) {
    return failure("store " + path + ": " + other.why, kStore);
  } catch (const Unfit&) {
  } catch (const rt::Failure&) {
  } catch (const rt::Stop&) {
  }
  return unreadable;
}

// What the rule gave; nothing, and the failure, when it was refused.
struct Reply {
  std::optional<rt::Data> value = {};
  rt::Failure failed = {};
};

Reply invoke(const Call& call, program::Machine& machine) {
  try {
    return {.value = call.command->rule->call(machine, call.values)};
  } catch (const rt::Failure& refused) {
    return {.failed = refused};
  }
}

// Lines are printed only of a call that ended well.
Output answer(const rt::meta::App& app, const Reply& reply, program::Machine& machine) {
  return reply.value ? Output{text_of(take_lines(machine)), {}, 0} : refused(app, reply.failed);
}

Output with_store(const rt::meta::App& app, const Call& call, program::Machine& machine, const std::string& path) {
  const CallLog log{variable(app, "LOG")};
  if (!log.usable()) return failure(log.unwritable(), kStore);
  const bool writes = call.command->rule->writes;
  const auto lock = acquire(path + ".lock", writes ? LockMode::Exclusive : LockMode::Shared);
  if (!lock) return store_failure(lock.error(), path);
  const auto bytes = read_file(path);
  if (!bytes) return store_failure(bytes.error(), path);
  // A missing store is the initial world.
  if (bytes->has_value()) {
    if (auto refused = load(app, machine, **bytes, path)) return *refused;
  }
  const Reply reply = invoke(call, machine);
  std::optional<std::string> wrote;
  // A rule that only reads holds the shared lock and never writes the store.
  if (writes && reply.value) {
    std::string encoded;
    try {
      encoded = encode_world(app, app.world(machine));
    } catch (const Full&) {
      return store_failure(StoreError::Full, path);
    }
    // Byte-identical: the commit is already on disk, so the replace is skipped.
    if (!bytes->has_value() || **bytes != encoded) {
      if (const auto replaced = replace_atomically(path, encoded); !replaced) {
        return store_failure(replaced.error(), path);
      }
      wrote = std::move(encoded);
    }
  }
  Output out = answer(app, reply, machine);
  // The call was made and the store has it: what is wrong is the log alone.
  const auto initial = [&app]() -> std::optional<std::string> {
    program::Machine fresh;
    try {
      return encode_world(app, app.world(fresh));
    } catch (const Full&) {
      return {};
    }
  };
  if (!log.add(app,
               {*call.command->rule, call.values, reply.value, reply.failed.name, *bytes, std::move(wrote), initial})) {
    out.err = log.unwritable() + "\n" + out.err;
  }
  return out;
}

}  // namespace

Output run(const rt::meta::App& app, const std::vector<std::string_view>& args, const std::string& store_override) {
  const std::string& bin = app.executable;
  const auto all = commands(app);
  const Parsed parsed = parse(all, args);
  if (const auto* help = std::get_if<Help>(&parsed)) {
    return help->to_stdout ? Output{help_text(bin, all), {}, 0} : Output{{}, help_text(bin, all), kUsage};
  }
  if (const auto* usage = std::get_if<Usage>(&parsed)) return failure(usage->message, kUsage);
  const Call& call = std::get<Call>(parsed);

  program::Machine machine;
  machine.out = std::make_unique<BufferedOut>();
  const auto file = store_file(app);
  try {
    if (file) return with_store(app, call, machine, store_override.empty() ? *file : store_override);
    Output out = answer(app, invoke(call, machine), machine);
    out.err = unlogged(app) + out.err;
    return out;
  } catch (const rt::Stop& stopped) {
    return failure(stopped.code + ": " + stopped.message, kRefused);
  } catch (const rt::Blocked& blocked) {
    return failure(blocked.code + ": " + blocked.message, kRefused);
  }
}

int main(const rt::meta::App& app, int argc, char** argv) {
  const std::vector<std::string_view> args(argv + std::min(argc, 1), argv + argc);
  // `<BIN>_STORE` replaces the store's path.
  return finish(run(app, args, variable(app, "STORE")));
}

}  // namespace lib::cli
