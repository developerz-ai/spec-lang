#include "rt/ahead.hpp"

#include <algorithm>

namespace rt::test {

namespace {
// How many things may fall due, and how much may run after each of them, before nobody looks any longer.
constexpr int kWatched = 1000;
// The same where the law says how far it looks: that may be an hour of a timer that rings every second.
constexpr int kWatchedForATime = 10'000;
}  // namespace

Watched watch(Waiting& ctx, const std::optional<Int>& longest, const std::vector<int>& timeless, Thunk<bool> changed) {
  const Time began = ctx.now();
  Watched seen;
  // The timers that rang since something changed, and changed nothing.
  std::vector<Dyn> idle;
  const auto is_idle = [&](const Due& due) {
    return due.kind == Due::Kind::timer && std::ranges::find(timeless, due.rule) != timeless.end() &&
           std::ranges::find(idle, due.what) != idle.end();
  };
  for (int i = 0; i < (longest ? kWatchedForATime : kWatched); ++i) {
    for (int ran = 0; ran < kWatched; ++ran) {
      const std::vector<Dyn> turns = ctx.ready();
      if (turns.empty()) break;
      ctx.perform(turns.front());
    }
    if (changed()) idle.clear();
    if (!ctx.ready().empty()) break;
    const std::vector<Due> due = ctx.what_is_due();
    if (std::ranges::all_of(due, is_idle)) {
      seen.rest = true;
      break;
    }
    const Due next = due.front();
    seen.end = next.at;
    if (longest && (next.at - began).n > *longest) break;
    ctx.comes_due(next);
    if (changed() || next.kind != Due::Kind::timer || !ctx.ready().empty()) {
      idle.clear();
    } else if (std::ranges::find(idle, next.what) == idle.end()) {
      idle.push_back(next.what);
    }
  }
  return seen;
}

}  // namespace rt::test
