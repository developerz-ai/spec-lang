// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/choice.hpp"

#include <algorithm>
#include <array>

namespace rt::test {

namespace {

// How much of what waits runs after each call that leads to a start.
constexpr int kSettled = 100;

using Kind = Choice::Kind;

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

// Of so many, one.
Int one_of(Rng& rng, std::size_t n) {
  return Int{n > 1 ? rng.below(n) : 0};
}

// How many things are due next, all at one time.
std::size_t tied(const std::vector<Due>& due) {
  const auto later = std::ranges::find_if(due, [&](const Due& x) { return x.at != due.front().at; });
  return static_cast<std::size_t>(later - due.begin());
}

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
  make(event, [&] { ctx.begin(event); });
  for (int i = 0; i < kSettled; ++i) {
    const std::vector<Dyn> turns = ctx.ready();
    if (turns.empty()) return;
    ctx.perform(turns[ctx.pick(turns.size())]);
  }
}

namespace {

// Time goes to the next moment, just before it or just after it: one at which something is due, or one that the world
// keeps, or a length of the program after it. Empty where none is to come.
std::optional<Choice> draw_moment(const Waiting& ctx, Rng& rng, const std::vector<Time>& lengths,
                                  const std::vector<Int>& kept, const std::vector<Due>& due) {
  const Int now = ctx.now().n;
  std::optional<Int> falls;
  if (!due.empty()) falls = std::max(due.front().at.n, now);
  std::optional<Int> edge;
  for (const Int& moment : kept) {
    for (const Time& length : lengths) {
      const Int at = moment + length.n;
      if (at > now && (!edge || at < *edge)) edge = at;
    }
  }
  const std::optional<Int> at = falls && (!edge || rng.chance(1, 2)) ? falls : edge;
  if (!at) return std::nullopt;
  const Int by = *at - now;
  const auto way = rng.below(4);
  if (way == 0 && falls == at) return Choice{.kind = Kind::due, .n = one_of(rng, tied(due))};
  if (way == 0) return Choice{.kind = Kind::advance, .n = by};
  return Choice{.kind = Kind::advance, .n = way == 1 ? std::max(by - 1_i, 1_i) : by + 1_i};
}

}  // namespace

std::optional<Choice> draw_choice(Waiting& ctx, Rng& rng, const Passing& passing, const std::vector<Time>& lengths,
                                  bool can_call, const std::function<std::vector<Int>()>& kept) {
  const std::size_t ready = ctx.ready().size();
  const std::size_t again = ctx.between.traced->again.size();
  const std::optional<Kind> kind = draw_kind(rng, {{{Kind::call, 4, can_call},
                                                    {Kind::ready, 4, ready > 0},
                                                    {Kind::advance, 2, passing.timed && !(passing.prompt && ready > 0)},
                                                    {Kind::again, 1, again > 0},
                                                    {Kind::crash, 1, passing.crashes}}});
  if (!kind) return std::nullopt;
  if (*kind == Kind::ready) return Choice{.kind = *kind, .n = one_of(rng, ready)};
  if (*kind == Kind::again) return Choice{.kind = *kind, .n = one_of(rng, again)};
  if (*kind != Kind::advance) return Choice{.kind = *kind};
  // Nothing settles after the one thing that is due, so a call can come between two that were due together.
  const std::vector<Due> due = ctx.what_is_due();
  if (kept && rng.chance(3, 4)) {
    if (const std::optional<Choice> near = draw_moment(ctx, rng, lengths, kept(), due)) return near;
  }
  if (!due.empty() && rng.below(2) == 0) return Choice{.kind = Kind::due, .n = one_of(rng, tied(due))};
  return Choice{.kind = *kind, .n = draw_length(rng, lengths).n};
}

bool happens(Waiting& ctx, const Choice& choice, const std::optional<int>& crash) {
  const auto n = static_cast<std::size_t>(choice.n.value());
  switch (choice.kind) {
    case Kind::call:
      break;
    case Kind::ready: {
      const std::vector<Dyn> turns = ctx.ready();
      if (n >= turns.size()) return false;
      ctx.perform(turns[n]);
      return true;
    }
    case Kind::again: {
      std::vector<Dyn>& again = ctx.between.traced->again;
      if (n >= again.size()) return false;
      const Dyn queued = again[n];
      again.erase(again.begin() + static_cast<std::ptrdiff_t>(n));
      ctx.deliver(queued);
      return true;
    }
    case Kind::due: {
      const std::vector<Due> due = ctx.what_is_due();
      if (n >= tied(due)) return false;
      ctx.comes_due(due[n]);
      return true;
    }
    case Kind::advance:
      ctx.advance(Time{choice.n});
      return true;
    case Kind::crash:
      // What had stopped half way is no more than its journal.
      if (crash) ctx.between.traced->watcher->happened(Event{*crash}, Reply{Dyn{unit}}, ctx.now());
      return true;
  }
  stop("E-RUNTIME", "a call is made by its suite");
}

}  // namespace rt::test
