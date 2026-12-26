// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/world.hpp"

#include <algorithm>
#include <iterator>
#include <limits>
#include <string>

namespace rt {

namespace {

// How many commits of one call may lose a race.
constexpr int kConflicts = 5;
// The most turns that may follow one call.
constexpr int kMost = 100'000;
// Who keeps it going is asked in so many turns at the end. A circle comes round in them.
constexpr int kLast = 1'000;
// How many things may fall due in one advance of a trace. A test has no such end: it says how far time goes.
constexpr int kFallen = 100;

void add(std::uint32_t& fault, Int n) {
  const Int sum = Int{fault} + n;
  if (n < 0_i || sum > Int{std::numeric_limits<std::uint32_t>::max()}) {
    stop("E-CLAIM", "a count of faults is from 0 to 2^32 - 1");
  }
  fault = static_cast<std::uint32_t>(sum.to_long());
}

// What is said when there would be more turns. `names`: who keeps it going.
std::string endless(const std::set<std::string>& names) {
  if (names.empty()) return "what waits does not come to an end";
  std::string said;
  for (auto it = names.begin(); it != names.end(); ++it) {
    if (it != names.begin()) said += std::next(it) == names.end() ? " and " : ", ";
    said += "`" + *it + "`";
  }
  return said + (names.size() == 1 ? " starts again and again" : " start each other again and again");
}

}  // namespace

bool Follows::turn() {
  if (turns_ == kMost) stop("E-RUNTIME", endless(going_) + ": " + std::to_string(kMost) + " turns followed one call");
  return ++turns_ > kMost - kLast;
}

Text show(Leg leg) {
  return leg == Leg::reply ? "reply" : "request";
}

// ---- calls ----

void Waiting::commit_one(Thunk<void> call) {
  struct Lost {};
  int lost = 0;
  while (between.faults.conflicts > 0) {
    // Only a call that would end well has a commit to lose.
    try {
      const auto step = atomic();
      call();
      throw Lost{};
    } catch (const Lost&) {
      --between.faults.conflicts;
    }
    if (++lost == kConflicts) fail("Contended");
  }
  call();
  committed();
}

void Waiting::committed() {
  Counters numbers = counters();
  numbers.commits = numbers.commits + 1_i;
  set_counters(numbers);
}

void Waiting::call_one(Thunk<void> call) {
  std::optional<Failure> refused;
  try {
    commit_one(call);
  } catch (const Failure& refusal) {
    refused = refusal;
  }
  settle();
  if (refused) throw *std::move(refused);
}

Reply Waiting::commit_event(Thunk<Event> event, std::optional<Event>& made) {
  return reply_of([&] {
    Dyn value{unit};
    commit_one([&] {
      made.reset();
      made = event();
      value = run(*made);
    });
    return value;
  });
}

Reply Waiting::called(Thunk<Event> event) {
  std::optional<Event> made;
  Reply reply = commit_event(event, made);
  if (made) happened(*made, reply);
  return reply;
}

void Waiting::happened(const Event& event, const Reply& reply) {
  if (!between.traced || between.traced->watcher == nullptr) return;
  Watcher& watcher = *between.traced->watcher;
  if (const std::optional<int> rule = on_behalf(event.rule)) {
    watcher.happened(Event{*rule, {event.args.begin() + 1, event.args.end()}}, reply, now());
  } else {
    watcher.happened(event, reply, now());
  }
}

// ---- the outside ----

void Waiting::send_one(const char* fails, Thunk<void> call, Thunk<void> again) {
  const CallEnd how = answer(fails != nullptr);
  if (how == CallEnd::loses_request) fail(fails);
  call();
  if (how == CallEnd::twice) again();
  if (how == CallEnd::loses_reply) fail(fails);
  if (how == CallEnd::crashes) throw PassEnd{PassEnd::How::paused};
}

// What a test asked for comes first, also in a trace that starts where the test ended.
CallEnd Waiting::answer(bool can_fail) {
  const std::optional<CallEnd> asked = can_fail ? between.faults.next() : std::nullopt;
  if (between.traced && between.traced->planned) {
    auto& [plan, made] = *between.traced->planned;
    const std::size_t n = made.size();
    made.push_back(can_fail);
    if (asked) return *asked;
    const bool is_hit = n == plan.from || (plan.on && n > plan.from);
    return is_hit && (can_fail || plan.how == CallEnd::crashes) ? plan.how : CallEnd::replies;
  }
  if (asked) return *asked;
  if (!between.traced || !between.traced->lossy) return CallEnd::replies;
  switch (pick(8)) {
    case 5:
      return can_fail ? CallEnd::loses_reply : CallEnd::replies;
    case 6:
      return can_fail ? CallEnd::loses_request : CallEnd::replies;
    case 7:
      return between.traced->crashes ? CallEnd::crashes : CallEnd::replies;
    default:
      return CallEnd::replies;
  }
}

std::optional<CallEnd> Faults::next() {
  const auto hits = [](std::uint32_t& left) {
    if (left == 0) return false;
    --left;
    return true;
  };
  if (hits(requests)) return CallEnd::loses_request;
  if (hits(replies)) return CallEnd::loses_reply;
  if (hits(twice)) return CallEnd::twice;
  return std::nullopt;
}

// ---- the queue ----

void Waiting::settle() {
  Follows call;
  settle(call);
}

void Waiting::settle(Follows& call) {
  while (true) {
    const std::vector<Dyn> turns = ready();
    if (turns.empty()) return;
    const Dyn& turn = turns[pick(turns.size())];
    if (!call.turn()) {
      perform(turn);
      continue;
    }
    const Text name = who(turn);
    const Int before = unfinished();
    perform(turn);
    if (unfinished() >= before) call.goes_on(name);
  }
}

void Waiting::take(const Dyn& queued) {
  if (const std::optional<Lane> own = lane(queued); own && between.traced) {
    std::erase_if(between.traced->again, [&](const Dyn& other) { return lane(other) == own; });
    between.traced->again.push_back(queued);
  }
  deliver(queued);
}

// ---- time ----

void Waiting::at(Time t) {
  if (t < 0_s) stop("E-CLAIM", "a time before the world began");
  set_time(t);
}

void Waiting::advance(Time d) {
  if (d < 0_s) stop("E-CLAIM", "time does not go back: `clock.advance` of less than nothing");
  const Time target = now() + d;
  for (int fell = 0; !between.traced || fell < kFallen; ++fell) {
    const std::vector<Due> due = what_is_due();
    if (due.empty() || due.front().at > target) return set_time(target);
    do_first(due);
    settle();
  }
}

void Waiting::drain() {
  Follows call;
  settle(call);
  while (true) {
    std::vector<Due> due = what_is_due();
    if (std::ranges::none_of(due, [](const Due& x) { return x.kind == Due::Kind::wake; })) return set_time(now());
    std::erase_if(due, [](const Due& x) { return x.kind == Due::Kind::timer; });
    call.turn();
    do_first(due);
    settle(call);
  }
}

std::vector<Due> Waiting::what_is_due() {
  std::vector<Due> all = due();
  if (between.traced) {
    const std::vector<int>& fires = between.traced->fires;
    std::erase_if(all, [&](const Due& x) {
      return x.kind == Due::Kind::timer && std::ranges::find(fires, x.rule) == fires.end();
    });
  }
  return all;
}

void Waiting::do_first(const std::vector<Due>& due) {
  if (due.empty()) return;
  const Time first = due.front().at;
  const auto later = std::ranges::find_if(due, [&](const Due& x) { return x.at != first; });
  comes_due(due[between.traced ? pick(static_cast<std::size_t>(later - due.begin())) : 0]);
}

void Waiting::comes_due(const Due& what) {
  set_now(std::max(now(), what.at));
  fall(what.what);
}

void Waiting::fire(Thunk<Event> event) {
  const std::size_t waited = between.traced ? ready().size() : 0;
  std::optional<Event> made;
  const Reply reply = commit_event(event, made);
  if (!made || !between.traced) return;
  const Watcher* watcher = between.traced->watcher;
  if (reply.ok() && watcher != nullptr && watcher->unmoved() && ready().size() == waited) return;
  happened(*made, reply);
}

void Waiting::passed(const Event& event) {
  committed();
  happened(event, Reply{Dyn{unit}});
}

// ---- what only a test says ----

void Waiting::conflict(Int n) {
  add(between.faults.conflicts, n);
}
void Waiting::duplicate(Int n) {
  add(between.faults.twice, n);
}
void Waiting::drop(Int n, Leg leg) {
  add(leg == Leg::reply ? between.faults.replies : between.faults.requests, n);
}

void Waiting::seed(Int n) {
  Counters numbers = counters();
  numbers.words = Int{static_cast<std::uint64_t>(n.value())};
  set_counters(numbers);
  between.seeded = true;
}

void Waiting::seed_world(std::uint64_t seed) {
  if (between.goes_on) return;
  Counters numbers = counters();
  numbers.seed = Int{seed};
  if (!between.seeded) numbers.words = numbers.seed;
  set_counters(numbers);
}

}  // namespace rt
