#include "rt/choice.hpp"

#include <algorithm>
#include <array>

namespace rt::test {

namespace {

// How much of what waits runs after each call that leads to a start.
constexpr int kSettled = 100;

enum class Kind { call, ready, advance, again, crash };

// A kind of what may come next, and how often it does beside the others.
struct Way {
  Kind kind;
  std::uint64_t weight;
  bool possible;
};

// One of the kinds of which there is something, by weight. Where only a call is possible nothing is drawn.
std::optional<Kind> draw_kind(Rng& rng, const std::array<Way, 5>& ways) {
  std::uint64_t sum = 0;
  for (const Way& way : ways) sum += way.possible ? way.weight : 0;
  if (sum == 0) return std::nullopt;
  if (ways[0].possible && sum == ways[0].weight) return ways[0].kind;
  std::uint64_t at = rng.below(sum);
  for (const Way& way : ways) {
    if (!way.possible) continue;
    if (at < way.weight) return way.kind;
    at -= way.weight;
  }
  return std::nullopt;
}

// A length of time near one that the program names, or any up to twice the longest.
Time draw_length(Rng& rng, const std::vector<Time>& named) {
  constexpr Time least = 1_ns;
  const auto how = rng.below(4);
  if (how == 3) {
    const Time longest = named.empty() ? 0_s : named.back();
    return std::max(Time{rng.between(0, (longest + longest).n)}, least);
  }
  const Time near = named.empty() ? 0_s : named[rng.below(named.size())];
  return std::max(near + std::array<Time, 3>{0_ns, least, -least}.at(how), least);
}

// While it lives, every order is drawn from the trace's own stream.
class Drawing {
 public:
  Drawing(Waiting& ctx, Rng& rng) : ctx_(ctx), rng_(rng) {
    ctx_.between.order = rng_;
  }
  ~Drawing() {
    if (ctx_.between.order) rng_ = *ctx_.between.order;
    ctx_.between.order.reset();
  }
  Drawing(const Drawing&) = delete;
  Drawing& operator=(const Drawing&) = delete;

 private:
  Waiting& ctx_;
  Rng& rng_;
};

}  // namespace

std::string named(const char* test, std::initializer_list<Text> args) {
  std::string name = test;
  const char* before = "(";
  for (const Text& arg : args) {
    name += before + arg;
    before = ", ";
  }
  return name + (args.size() == 0 ? "()" : ")");
}

void begins(Waiting& ctx, const std::string& name) {
  ctx.seed_world(seed_for(ctx.between.base, name + "#world", 0));
  ctx.between.order = Rng{seed_for(ctx.between.base, name + "#order", 0)};
}

void lead(Waiting& ctx, Rng& rng, const Event& event) {
  if (!ctx.between.traced) ctx.between.traced.emplace();
  const Drawing drawing{ctx, rng};
  ctx.begin(event);
  for (int i = 0; i < kSettled; ++i) {
    const std::vector<Dyn> turns = ctx.ready();
    if (turns.empty()) return;
    ctx.perform(turns[ctx.pick(turns.size())]);
  }
}

bool choose(Waiting& ctx, Rng& rng, const Choices& from) {
  const std::vector<Dyn> turns = ctx.ready();
  std::vector<Dyn>& again = ctx.between.traced->again;
  const std::optional<Kind> kind = draw_kind(rng, {{{Kind::call, 4, static_cast<bool>(from.call)},
                                                    {Kind::ready, 4, !turns.empty()},
                                                    {Kind::advance, 2, from.passing.timed},
                                                    {Kind::again, 1, !again.empty()},
                                                    {Kind::crash, 1, from.passing.crashes}}});
  if (!kind) return false;
  switch (*kind) {
    case Kind::call: {
      const Event event = from.call();
      const Drawing drawing{ctx, rng};
      ctx.begin(event);
      break;
    }
    case Kind::ready: {
      const Drawing drawing{ctx, rng};
      ctx.perform(turns[ctx.pick(turns.size())]);
      break;
    }
    case Kind::advance: {
      // Nothing settles after the one thing that is due, so a call can come between two that were due together.
      const std::vector<Due> due = ctx.what_is_due();
      if (!due.empty() && rng.below(2) == 0) {
        const Drawing drawing{ctx, rng};
        ctx.do_first(due);
        break;
      }
      const Time length = draw_length(rng, from.lengths);
      const Drawing drawing{ctx, rng};
      ctx.advance(length);
      break;
    }
    case Kind::again: {
      const Drawing drawing{ctx, rng};
      const auto n = again.begin() + static_cast<std::ptrdiff_t>(ctx.pick(again.size()));
      const Dyn queued = *n;
      again.erase(n);
      ctx.deliver(queued);
      break;
    }
    case Kind::crash:
      // What had stopped half way is no more than its journal.
      if (from.crash) ctx.between.traced->watcher->happened(Event{*from.crash}, Reply{Dyn{unit}}, ctx.now());
      break;
  }
  return true;
}

}  // namespace rt::test
