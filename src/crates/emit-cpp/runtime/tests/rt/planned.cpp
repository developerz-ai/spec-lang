#include "rt/planned.hpp"

namespace rt::test {

namespace {

// The calls to the outside of one scene that are made to go wrong.
constexpr std::size_t kCalls = 8;
// How much may happen after the call.
constexpr int kFollowed = 200;

// What waits runs and what sleeps goes on at its time, until no run is left.
void end_runs(Waiting& ctx) {
  for (int i = 0; i < kFollowed; ++i) {
    if (const std::vector<Dyn> turns = ctx.ready(); !turns.empty()) {
      ctx.perform(turns.front());
      continue;
    }
    const std::vector<Due> due = ctx.what_is_due();
    if (std::ranges::none_of(due, [](const Due& x) { return x.kind == Due::Kind::wake; })) return;
    ctx.comes_due(due.front());
  }
}

}  // namespace

std::vector<Point> faults_of(std::uint64_t scene, const std::vector<bool>& made, bool crashes) {
  std::vector<Point> all;
  for (std::size_t call = 0; call < std::min(made.size(), kCalls); ++call) {
    if (made[call]) {
      all.push_back({scene, {call, false, CallEnd::loses_reply}});
      all.push_back({scene, {call, false, CallEnd::loses_request}});
      all.push_back({scene, {call, true, CallEnd::loses_reply}});
    }
    if (crashes) all.push_back({scene, {call, false, CallEnd::crashes}});
  }
  if (!made.empty()) all.push_back({scene, {}, true});
  return all;
}

void follow(Tasks& ctx, const std::optional<Event>& call, bool twice) {
  const auto begin = [&] {
    make(*call, [&] { ctx.begin(*call); });
  };
  if (call) {
    begin();
  } else if (const std::vector<Due> due = ctx.what_is_due(); !due.empty()) {
    ctx.comes_due(due.front());
  }
  end_runs(ctx);
  if (!twice) return;
  if (call && ctx.task(call->rule) != nullptr) {
    begin();
  } else {
    std::vector<Dyn>& again = ctx.between.traced->again;
    if (again.empty()) return;
    const Dyn last = again.back();
    again.pop_back();
    ctx.deliver(last);
  }
  end_runs(ctx);
}

}  // namespace rt::test
