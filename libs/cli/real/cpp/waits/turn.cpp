// The `cli` library's runtime for C++ (libs/cli/real/cpp): a turn of an app in which something waits.
#include "lib/cli/waits/turn.hpp"

#include <algorithm>
#include <iterator>
#include <memory>

#include "lib/cli/out.hpp"
#include "lib/cli/waits/form.hpp"
#include "rt/live.hpp"

namespace lib::cli::waits {

namespace {

using namespace rt::literals;

// How much one turn does: whoever waits for the lock has it soon.
constexpr std::size_t kMost = 10'000;

// How long the store may be behind when nothing but the time changed: that will be done again, the same.
constexpr rt::Time kBehind = 1_min;

void expect(const std::expected<void, StoreError>& done, const std::string& path) {
  if (!done) throw Ended{store_failure(done.error(), path)};
}

}  // namespace

Held::Held() {
  machine.out = std::make_unique<BufferedOut>();
}

rt::Waiting* Turns::live(Held& held) const {
  return app_.waits.live ? &app_.waits.live(held.machine) : nullptr;
}

rt::Time Turns::time_of(Held& held) const {
  const auto* world = live(held);
  return world == nullptr ? 0_s : world->now();
}

rt::Time Turns::now(Held& held) const {
  const rt::Time now = app_.clock.now();
  auto* world = live(held);
  if (world == nullptr) return now;
  world->between.is_app = true;
  if (held.begins) {
    rt::live::start(*world, now);
    app_.waits.settle(held.machine);
  }
  return std::max(now, world->now());
}

Left Turns::take(Request* request, const Last& last) {
  Left left;
  hold(true, [&](Held& held) { left = perform(held, request); }, [&] { last(left); });
  return left;
}

Left Turns::sent(std::size_t count, const Last& last) {
  Left rest;
  const auto body = [&](Held& held) {
    const rt::Time time = now(held);
    held.lines.erase(held.lines.begin(), held.lines.begin() + static_cast<std::ptrdiff_t>(count));
    rest = left(held, time);
  };
  hold(true, body, [&] { last(rest); });
  return rest;
}

void Turns::look(Request& request) {
  const auto body = [&](Held& held) {
    const rt::Time time = now(held);
    if (!held.lines.empty()) return;
    if (auto* world = live(held)) {
      if (rt::live::is_busy(*world, time)) return;
      world->set_time(time);
    }
    answer(held, request);
  };
  hold(false, body, [] {});
}

bool Turns::changed() const {
  return app_.path && mark_of(*app_.path) != mark_;
}

// The lock from before the read until after the write, which only a turn that has it for itself makes.
void Turns::hold(bool writes, const std::function<void(Held&)>& body, const std::function<void()>& last) {
  if (!app_.path) {
    if (!own_) own_.emplace();
    body(*own_);
    own_->begins = false;
    return;
  }
  const std::string& path = *app_.path;
  const auto lock = acquire(path + ".lock", writes ? LockMode::Exclusive : LockMode::Shared);
  if (!lock && lock.error() == StoreError::Contended) throw Contended{};
  if (!lock) throw Ended{store_failure(lock.error(), path)};
  const auto old = read_file(path);
  if (!old) throw Ended{store_failure(old.error(), path)};
  Held held;
  if (*old) load(app_, held, **old);
  const rt::Time at = time_of(held);
  const auto before = held.begins ? std::nullopt : beside(app_, held);
  body(held);
  const bool is_late = time_of(held) - at >= kBehind;
  if (writes && (is_late || !before || before != beside(app_, held))) {
    const std::string bytes = dump(app_, held);
    if (*old != bytes) expect(replace_atomically(path, bytes), path);
  }
  mark_ = mark_of(path);
  if (writes) last();
}

Left Turns::perform(Held& held, Request* request) const {
  const rt::Time time = now(held);
  auto* world = live(held);
  const auto since = world == nullptr ? std::nullopt : rt::live::next(*world);
  std::size_t room = kMost;
  std::size_t fell = go_on(held, time, room);
  if (room > 0) {
    if (world != nullptr) world->set_time(time);
    if (request != nullptr && !request->reply) {
      answer(held, *request);
      --room;
      fell += go_on(held, time, room);
    }
  }
  Left rest = left(held, time);
  rest.fell = fell;
  rest.since = since;
  return rest;
}

std::size_t Turns::go_on(Held& held, rt::Time now, std::size_t& room) const {
  auto* world = live(held);
  std::size_t fell = 0;
  while (world != nullptr && room > 0) {
    const auto did = rt::live::advance(*world, now);
    if (did == rt::live::Did::nothing) break;
    --room;
    if (did == rt::live::Did::fell) ++fell;
    // What was said is kept until somebody has sent it.
    std::ranges::move(take_lines(held.machine), std::back_inserter(held.lines));
  }
  return fell;
}

void Turns::answer(Held& held, Request& request) const {
  const Call& call = request.call;
  Reply reply;
  const auto run = [&] {
    static_cast<void>(call.command->rule->call(held.machine, call.values));
  };
  try {
    if (auto* world = live(held)) {
      world->commit(run);
    } else {
      run();
    }
  } catch (const rt::Failure& refused) {
    reply.refused = refused.name;
  }
  reply.answer = take_lines(held.machine);
  request.reply = std::move(reply);
}

Left Turns::left(Held& held, rt::Time now) const {
  Left rest;
  rest.lines = held.lines;
  if (auto* world = live(held)) {
    rest.more = rt::live::is_busy(*world, now);
    rest.next = rt::live::next(*world);
  }
  return rest;
}

}  // namespace lib::cli::waits
