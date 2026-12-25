// The `cli` library's runtime for C++ (libs/cli/real/cpp): a turn of an app in which something waits.
#include "lib/cli/waits/turn.hpp"

#include <unistd.h>

#include <algorithm>
#include <exception>
#include <iterator>
#include <memory>
#include <utility>

#include "lib/cli/out.hpp"
#include "lib/cli/waits/form.hpp"
#include "rt/live.hpp"
#include "rt/task.hpp"

namespace lib::cli::waits {

namespace {

using namespace rt::literals;

// How much one turn does: whoever waits for the lock has it soon.
constexpr std::size_t kMost = 10'000;

// How long the store may be behind when nothing but the time changed: that will be done again, the same.
constexpr rt::Time kBehind = 1_min;

Left left_of(Held& held, rt::Time now) {
  Left left;
  left.lines = held.lines;
  if (auto* world = held.live()) {
    left.more = rt::live::is_busy(*world, now);
    left.next = rt::live::next(*world);
  }
  return left;
}

// The time of a turn: the clock's, and never less than the world has seen.
rt::Time now_of(Held& held) {
  const rt::Time now = held.app.clock.now();
  auto* world = held.live();
  if (world == nullptr) return now;
  world->between.is_app = true;
  if (held.begins) {
    rt::live::start(*world, now);
    held.app.waits.settle(held.machine);
  }
  return std::max(now, world->now());
}

// What was said is kept until somebody has sent it.
void keep_lines(Held& held) {
  std::ranges::move(take_lines(held.machine), std::back_inserter(held.lines));
}

// How much a turn may still do, and what it did.
struct Room {
  std::size_t left = kMost;
  std::size_t fell = 0;
};

// Does what is ready and what is due while there is room.
void go_on(Held& held, rt::Time now, Room& room) {
  auto* world = held.live();
  while (world != nullptr && room.left > 0) {
    const auto did = rt::live::advance(*world, now);
    if (did == rt::live::Did::nothing) return;
    --room.left;
    if (did == rt::live::Did::fell) ++room.fell;
    keep_lines(held);
  }
}

// Makes the call, then what it makes ready. One that takes a stop as its reply is undone by it, and nothing else is; an
// exception of the runtime is a stop.
void attempt(Held& held, Request& request, const std::function<void()>& then) {
  const std::size_t lines = held.lines.size();
  auto* tasks = held.asking();
  const auto calls = tasks == nullptr ? std::vector<rt::Outgoing>{} : tasks->outside.calls;
  const auto undone = [&](const std::string& code) {
    held.lines.resize(lines);
    if (tasks != nullptr) tasks->outside.calls = calls;
    return request.stopped(code);
  };
  try {
    const auto step = held.machine.atomic();
    request.make(held);
    keep_lines(held);
    then();
  } catch (const rt::Stop& stopped) {
    if (!undone(stopped.code)) throw;
  } catch (const rt::Blocked& blocked) {
    if (!undone(blocked.code)) throw;
  } catch (const std::exception& raised) {
    if (!undone(stop_of(raised))) throw;
  }
}

// The first of the lines, which were said. Another process may have written a store that has none.
void take_out(Held& held, std::size_t count) {
  const auto end = held.lines.begin() + static_cast<std::ptrdiff_t>(std::min(count, held.lines.size()));
  held.lines.erase(held.lines.begin(), end);
}

Left perform(Held& held, const std::vector<Request*>& requests, Calls& calls) {
  const rt::Time now = now_of(held);
  auto* world = held.live();
  auto* tasks = held.asking();
  const auto since = world == nullptr ? std::nullopt : rt::live::next(*world);
  Room room;
  go_on(held, now, room);
  if (world != nullptr && room.left > 0) {
    world->set_time(now);
    if (tasks != nullptr) calls.arrive(*tasks);
    go_on(held, now, room);
  }
  for (Request* request : requests) {
    if (room.left == 0) break;
    --room.left;
    attempt(held, *request, [&] { go_on(held, now, room); });
  }
  if (tasks != nullptr) calls.take(*tasks);
  Left left = left_of(held, now);
  left.fell = room.fell;
  left.since = since;
  return left;
}

}  // namespace

std::string stop_of(const std::exception& raised) {
  write_all(STDERR_FILENO, "error: " + bug_of(raised) + "\n");
  return "E-RUNTIME";
}

Held::Held(const App& of) : app(of) {
  machine.out = std::make_unique<BufferedOut>();
}

rt::Waiting* Held::live() {
  return app.waits.live ? &app.waits.live(machine) : nullptr;
}

rt::Tasks* Held::asking() {
  return app.waits.asking ? &app.waits.asking(machine) : nullptr;
}

rt::Time Held::time() {
  const auto* world = live();
  return world == nullptr ? 0_s : world->now();
}

rt::Data Held::call(const rt::meta::Callable& callable, const rt::meta::Args& values) {
  auto* world = live();
  if (world == nullptr || !callable.rule) return callable.call(machine, values);
  return world->commit([&] { return callable.call(machine, values); });
}

Left Turns::take(const std::vector<Request*>& requests, std::size_t said, const Last& last) {
  Left left;
  const auto before = calls_.before();
  try {
    const auto body = [&](Held& held) {
      take_out(held, said);
      left = perform(held, requests, calls_);
    };
    hold(true, body, [&] { last(left); });
  } catch (...) {
    calls_.go_back(before);
    throw;
  }
  return left;
}

Left Turns::sent(std::size_t count, const Last& last) {
  Left left;
  const auto body = [&](Held& held) {
    const rt::Time now = now_of(held);
    take_out(held, count);
    left = left_of(held, now);
  };
  hold(true, body, [&] { last(left); });
  return left;
}

bool Turns::look(Request& request, bool stays) {
  bool is_made = false;
  const auto body = [&](Held& held) {
    const rt::Time now = now_of(held);
    const std::size_t said = held.lines.size();
    if (said > 0 && !stays) return;
    if (auto* world = held.live()) {
      if (rt::live::is_busy(*world, now)) return;
      if (const auto* tasks = held.asking(); tasks != nullptr && calls_.is_idle(*tasks)) return;
      world->set_time(now);
    }
    attempt(held, request, [] {});
    is_made = held.lines.size() == said;
    held.lines.resize(said);
  };
  hold(false, body, [] {});
  return is_made;
}

bool Turns::changed() const {
  return app_.path && mark_of(*app_.path) != mark_;
}

// The lock from before the read until after the write, which only a turn that has it for itself makes.
void Turns::hold(bool writes, const std::function<void(Held&)>& body, const std::function<void()>& last) {
  // Gone until the turn has come to its end: what throws on the way leaves a world that nobody knows.
  std::unique_ptr<Known> known = std::move(known_);
  if (!app_.path) {
    if (known == nullptr) known = std::make_unique<Known>(app_);
    body(known->held);
    known->held.begins = false;
    known_ = std::move(known);
    return;
  }
  const std::string& path = *app_.path;
  std::optional<Lock> lock;
  // The file is replaced whole, so whoever only reads needs nobody to wait while it is the same.
  if (writes || known == nullptr || changed()) {
    auto taken = acquire(path + ".lock", writes ? LockMode::Exclusive : LockMode::Shared, patience_);
    if (!taken) {
      known_ = std::move(known);
      throw Unstored{taken.error()};
    }
    lock = *std::move(taken);
  }
  if (known == nullptr || changed()) known = read(path);
  {
    auto step = known->held.machine.atomic();
    body(known->held);
    if (!writes || !write(path, *known)) step.cancel();
  }
  if (writes) last();
  // A world that has not begun in the store begins anew.
  if (!known->held.begins) known_ = std::move(known);
}

std::unique_ptr<Turns::Known> Turns::read(const std::string& path) {
  auto known = std::make_unique<Known>(app_);
  mark_ = mark_of(path);
  auto bytes = read_file(path);
  if (!bytes) throw Unstored{bytes.error()};
  if (*bytes) load(app_, known->held, **bytes);
  known->bytes = *std::move(bytes);
  known->at = known->held.time();
  if (!known->held.begins) known->beside = beside(app_, known->held);
  return known;
}

bool Turns::write(const std::string& path, Known& known) {
  Held& held = known.held;
  auto now = beside(app_, held);
  if (now && now == known.beside && held.time() - known.at < kBehind) return false;
  std::string bytes = dump(app_, held);
  if (known.bytes != bytes) {
    if (const auto done = replace_atomically(path, bytes); !done) throw Unstored{done.error()};
  }
  mark_ = mark_of(path);
  held.begins = false;
  known.bytes = std::move(bytes);
  known.at = held.time();
  known.beside = std::move(now);
  return true;
}

}  // namespace lib::cli::waits
