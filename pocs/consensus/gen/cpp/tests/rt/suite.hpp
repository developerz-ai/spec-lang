// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Runs every check of a program as `spec-lang test` does and prints one JSON line per check:
// {"check": "<name>", "status": "pass" | "fail" | "blocked"}, and what a passing one saw as "digest".
// A `@cases` row, a test (its `@given` world, then its steps), a property (generated arguments), a law
// (random traces, or generated arguments where it is over values).
#pragma once

#include <algorithm>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include "rt/budget.hpp"
#include "rt/digest.hpp"
#include "rt/draw.hpp"
#include "rt/random.hpp"
#include "rt/thunk.hpp"
#include "rt/value.hpp"

namespace rt::test {

// What to run: the counts and the base seed, by default those of `spec-lang test`, and which checks.
struct Config {
  std::uint64_t seed = 0;
  std::uint64_t runs = 100;
  std::uint64_t traces = 200;
  std::uint64_t steps = 40;
  std::uint64_t prefix = 10;
  // The checks whose index, counted from 0, leaves `shard` when divided by `shards`.
  std::uint64_t shard = 0;
  std::uint64_t shards = 1;
};

// The body of `main`: reads the options, runs `checks` where deep calls have room, and gives the exit code: 0,
// 1 when a check failed, 2 for options that are none. With `hides` a failure does not say what it saw: a value in it may
// have a label.
int run_checks(int argc, char** argv, const std::function<void(const Config&)>& checks, bool hides);

// Why a check did not pass, with the toolchain's diagnostic code.
struct Diag {
  std::string code;
  std::string message;
};

// The exception being handled, as a diagnostic. Call only inside a catch block.
Diag current_diag();

// How much a run that did not pass says of its check: anything that is wrong more than a hole, a hole more than a
// foreign body.
enum class Weight { Foreign, Hole, Failed };
Weight weight(const Diag& diag);

// Of the diagnostics `run` gives for the numbers below `count` the heaviest, then the lowest; empty when each passed.
// Nothing outweighs a failure, so the first is the last.
template <class F>
auto heaviest(std::uint64_t count, F&& run) -> decltype(run(count)) {
  decltype(run(count)) found;
  for (std::uint64_t i = 0; i < count; ++i) {
    auto ended = run(i);
    if (!ended || (found && weight(*ended) <= weight(*found))) continue;
    found = std::move(ended);
    if (weight(*found) == Weight::Failed) break;
  }
  return found;
}

// How a step or a `@cases` row went: its value or its refusal as text, and whether it is the expected one.
struct Answer {
  std::string reply;
  bool holds = false;
  std::string wanted;
};

template <class T>
Answer compared(Thunk<T> subject, Thunk<T> wanted) {
  std::optional<T> got;
  Answer answer;
  try {
    got.emplace(subject());
    answer.reply = str(*got);
  } catch (const Failure& refusal) {
    answer.reply = str(refusal);
  }
  const T want = wanted();
  answer.wanted = str(want);
  answer.holds = got.has_value() && *got == want;
  return answer;
}

// `subject` evaluated, then `wanted`: the same value.
template <class F, class G>
Answer gives(const F& subject, const G& wanted) {
  return compared<std::decay_t<std::invoke_result_t<const G&>>>(subject, wanted);
}

// `subject` evaluated, then `wanted`: refused with its name and, where it has data, its data.
Answer refuses(Thunk<void> subject, Thunk<Failure> wanted);

// A test's `->` step: what it replied is part of the run, and another reply than the expected one ends it.
void step(const Answer& answer);
// A parameter of the test being run.
template <class T>
void argument(const char* name, const T& value) {
  record(line(name, value));
}

// The lines printed: a check that passed with the digest of what it saw, or one that did not.
void report_pass(const std::string& check, const Digest& seen);
void report(const std::string& check, const Diag& diag);

// How one run of a test ended: its machine and what it saw, or why it has no end.
template <class Machine>
struct Run {
  std::unique_ptr<const Machine> machine = {};
  std::optional<Diag> diag = {};
  std::string lines = {};
};

// With how many sets of its other parameters a law is asked.
inline constexpr std::uint64_t kSets = 8;

template <class Machine, class World, class Typed>
class Suite {
 public:
  using RunT = Run<Machine>;
  using GenT = Gen<Typed>;
  using SeenT = Seen<Typed>;
  using SightsT = Sights<Typed>;
  using MentionsT = Mentions<Typed>;
  // Builds the world a test starts from; empty for the initial one.
  using Given = std::function<void(Suite&, Machine&)>;
  using Steps = std::function<void(Machine&)>;
  using Row = Answer (*)(Machine&);

  struct RuleDriver {
    std::function<Event(GenT)> draw;
    std::function<Reply(Machine&, const Event&)> call;
    // Shows every value the arguments of a call hold.
    std::function<void(const Event&, SeenT&)> see;
  };
  // A law with its parameters besides its traces drawn: whether it holds on a trace and the one beside it, which is empty
  // where the law compares no two, and the lines that name what was drawn (empty when it has no such parameter).
  struct Bound {
    std::function<bool(Machine&, const Trace<World>&, const Trace<World>&)> holds;
    std::function<std::string()> drawn = {};
  };
  struct LawDef {
    std::string name;
    std::function<Bound(GenT)> bind;
    std::vector<int> traced;
    std::vector<int> start;
    // Whether the law, when it holds of a trace, holds of every prefix of it. Any other is judged on each prefix.
    bool whole_decides;
    // The laws, by index, whose `false` on a drawn world keeps a trace of this one from starting there; this one is
    // among them when it is assumed there.
    std::vector<std::size_t> starts_under;
    // Whether it has parameters besides its traces.
    bool has_params;
    // What the draws of its traces lean on.
    MentionsT mentions;
  };

  explicit Suite(const Config& config) : config_(config) {}
  virtual ~Suite() = default;

  // A start world: `whole`, or with some states as they are in the initial one.
  std::function<World(GenT, bool)> draw_world;
  // Shows every value a world holds, a state after the other.
  std::function<void(const World&, SeenT&)> see_world;
  // `<state> = <value>` for each state, in order.
  std::function<std::string(const World&)> world_lines;
  std::map<int, RuleDriver> rules;
  std::vector<LawDef> laws;

  // ---- tests ----

  // One run of a test: its `@given` world, then its steps.
  RunT run(const Given& given, const Steps& steps) {
    std::unique_ptr<Machine> machine;
    budget::refill();
    try {
      machine = std::make_unique<Machine>();
      prepare(*machine);
      if (given) given(*this, *machine);
    } catch (const GivenEnd& end) {
      return RunT{{}, end.diag};
    } catch (...) {
      return failed();
    }
    // A parent's run took turns of the same count.
    budget::refill();
    std::string lines;
    try {
      const Recording on{lines};
      steps(*machine);
    } catch (const Failure& f) {
      return RunT{{}, Diag{"F-TEST", "this step was refused: " + show(f)}};
    } catch (...) {
      return failed();
    }
    lines += world_lines(machine->world);
    return RunT{std::move(machine), {}, std::move(lines)};
  }

  // `@given(test)`: this machine goes on from the end of another test, which is run once and remembered.
  void starts_from(Machine& m, int test, const char* name, const Given& given, const Steps& steps) {
    const Machine& end = end_of(test, name, given, steps);
    m.world = end.world;
    // Where something waits, that goes on too, and the seed with it.
    if constexpr (requires { m.kernel; }) m.kernel = end.kernel;
    if constexpr (requires { m.between; }) m.between.goes_on = true;
  }

  // The same behind another item: `join` puts the end of that test over the world that stands, and fails where an item
  // before says otherwise.
  template <class Join>
  void joins(int test, const char* name, const Given& given, const Steps& steps, const Join& join) {
    const Machine& end = end_of(test, name, given, steps);
    try {
      join(end);
    } catch (const Failure&) {
      const char* why = " and an item of the `@given` before it leave different worlds";
      throw GivenEnd{Diag{"E-WORLD", std::string{"`"} + name + "`" + why}};
    }
  }

  // A test without parameters, as a check.
  void test(const std::string& name, int id, const Given& given, const Steps& steps) {
    if (mine()) settle(name, remembered(id, given, steps));
  }

  // A `@cases` row on a fn.
  void case_fn(const char* name, Row row) {
    if (!mine()) return;
    budget::refill();
    try {
      Machine machine;
      const Answer answer = row(machine);
      expect_row(answer);
      Digest seen;
      seen.add(answer.reply + "\n");
      report_pass(name, seen);
    } catch (...) {
      settle(name, failed());
    }
  }

  // A `@cases` row on a test: `row` runs the steps with the row's values and compares what the body gave.
  void case_test(const char* name, const Given& given, Row row) {
    if (!mine()) return;
    std::string reply;
    RunT r = run(given, [&](Machine& machine) {
      const Answer answer = row(machine);
      expect_row(answer);
      reply = answer.reply;
    });
    r.lines += reply + "\n";
    settle(name, r);
  }

  // A property: `draw` gives each run's steps, their arguments drawn from the run's own seed.
  void property(const std::string& name, const std::string& decl, const Given& given, const MentionsT& mentions,
                const std::function<Steps(GenT)>& draw) {
    if (!mine()) return;
    Digest seen;
    const auto ended = heaviest(config_.runs, [&](std::uint64_t i) -> std::optional<Diag> {
      Rng rng{seed_for(config_.seed, decl, i)};
      const SightsT nothing;
      SightsT drawn;
      RunT r;
      try {
        budget::refill();
        r = run(given, draw(GenT{rng, mentions, nothing, drawn}));
      } catch (...) {
        r = failed();
      }
      if (r.diag) return Diag{r.diag->code, r.diag->message + " (run " + std::to_string(i) + ")"};
      seen.add(r.lines);
      return std::nullopt;
    });
    settle(name, ended, seen);
  }

  // A law: every trace must hold.
  void law(std::size_t index) {
    if (!mine()) return;
    Digest seen;
    settle(laws[index].name, heaviest(config_.traces, [&](std::uint64_t i) { return trace(index, i, seen); }), seen);
  }

  // A law over values: a property that is one claim. Without a parameter there is one way to ask.
  void value_law(std::size_t index) {
    if (!mine()) return;
    const LawDef& def = laws[index];
    Digest seen;
    const auto run = [&](std::uint64_t i) -> std::optional<Diag> {
      Rng rng{seed_for(config_.seed, def.name, i)};
      const SightsT nothing;
      SightsT drawn;
      try {
        budget::refill();
        const Bound bound = def.bind(GenT{rng, def.mentions, nothing, drawn});
        if (bound.drawn) seen.add(bound.drawn());
        const std::optional<How> how = ask(def, bound, {}, {});
        if (!how) return std::nullopt;
        if (how->stopped) return how->stopped;
        return Diag{"F-LAW", "law " + def.name + " is false (run " + std::to_string(i) + ")"};
      } catch (...) {
        return current_diag();
      }
    };
    settle(def.name, heaviest(def.has_params ? config_.runs : 1, run), seen);
  }

 protected:
  // A call, its reply, and when it was.
  struct Called {
    Event event;
    Reply reply;
    Int at = {};
  };
  // One executed trace: its steps, and the start world followed by the world after each step.
  struct Walk {
    std::vector<Called> steps;
    std::vector<World> worlds;
    // Why the call after the last step has no reply. The steps before it are a trace all the same.
    std::optional<Diag> stopped = {};
    Trace<World> trace(std::size_t n) const {
      Trace<World> t;
      for (std::size_t i = 0; i < n && i < steps.size(); ++i) {
        t.steps.push_back(Step<World>{steps[i].event, steps[i].reply, worlds[i], worlds[i + 1], steps[i].at});
      }
      for (std::size_t i = 0; i < worlds.size() && i < n + 1; ++i) t.states.push_back(worlds[i]);
      return t;
    }
  };

  // What a law is judged on: a run, or two that begin in one world.
  struct Runs {
    Walk first;
    std::optional<Walk> second = {};
    // How many steps each of two has wherever the law is asked: as far as they had come after each turn.
    std::vector<std::pair<std::size_t, std::size_t>> ends = {};
  };

  // What a machine is told before a test begins.
  virtual void prepare(Machine&) const {}
  // Puts a fresh machine where trace `i` of a law begins: at `start`, or where random calls lead.
  virtual void to_start(Machine& m, Rng& rng, std::size_t law, [[maybe_unused]] std::uint64_t i,
                        const std::optional<World>& start) {
    const LawDef& def = laws[law];
    budget::refill();
    if (start) {
      m.world = *start;
    } else {
      for (auto calls = leading(rng, def); calls > 0; --calls) {
        const Event e = random_event(m, rng, def, def.start);
        rules.at(e.rule).call(m, e);
      }
    }
  }
  // A call from outside is the next step.
  virtual void step(Machine& m, Walk& walk, const Event& event) {
    walk.steps.push_back({event, rules.at(event.rule).call(m, event)});
    walk.worlds.push_back(m.world);
  }
  // Trace `i` of a law.
  virtual Walk generate(Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) {
    const LawDef& def = laws[law];
    Machine m;
    to_start(m, rng, law, i, start);
    Walk walk{{}, {m.world}};
    for (std::uint64_t made = 0; made < config_.steps; ++made) {
      const Event e = random_event(m, rng, def, def.traced);
      try {
        step(m, walk, e);
      } catch (...) {
        walk.stopped = current_diag();
        break;
      }
    }
    return walk;
  }
  // The same, and the run beside it where the law compares two.
  virtual Runs runs(Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) {
    return Runs{generate(rng, law, i, start)};
  }
  // How many calls lead to the start of a trace.
  std::uint64_t leading(Rng& rng, const LawDef& def) const {
    const std::uint64_t calls = rng.below(config_.prefix + 1);
    // Where every rule of the modules reaches a foreign body, only the initial world is known to be reached.
    return def.start.empty() ? 0 : calls;
  }
  Event random_event(Machine& m, Rng& rng, const LawDef& def, const std::vector<int>& from) {
    if (from.empty()) stop("E-GEN", "a trace with no rules");
    const int rule = from[rng.below(from.size())];
    SightsT there;
    there.see([&](SeenT& seen) { see_world(m.world, seen); });
    SightsT drawn;
    return rules.at(rule).draw(GenT{rng, def.mentions, there, drawn});
  }

  const Config config_;

 private:
  // Thrown by a `@given` item that ends the test before its steps.
  struct GivenEnd {
    Diag diag;
  };

  // Whether the check about to run is one of this shard's.
  bool mine() {
    return next_check_++ % config_.shards == config_.shard;
  }

  static RunT failed() {
    return RunT{{}, current_diag()};
  }

  const RunT& remembered(int test, const Given& given, const Steps& steps) {
    const auto found = ends_.find(test);
    return found != ends_.end() ? found->second : ends_.emplace(test, run(given, steps)).first->second;
  }

  // Where a test ended that another starts from; when it did not end well, neither does the other.
  const Machine& end_of(int test, const char* name, const Given& given, const Steps& steps) {
    const RunT& r = remembered(test, given, steps);
    if (!r.diag) return *r.machine;
    if (weight(*r.diag) == Weight::Foreign) {
      throw GivenEnd{Diag{"B-FOREIGN", std::string{"blocked by "} + name + ", which reached a foreign body"}};
    }
    throw GivenEnd{Diag{"F-BLOCKED", std::string{"blocked by "} + name}};
  }

  static void expect_row(const Answer& answer) {
    if (!answer.holds) throw Stop{"F-CASE", "the case gave " + answer.reply + ", expected " + answer.wanted};
  }

  void settle(const std::string& name, const RunT& r) {
    Digest seen;
    seen.add(r.lines);
    settle(name, r.diag, seen);
  }

  static void settle(const std::string& name, const std::optional<Diag>& ended, const Digest& seen) {
    if (ended) {
      report(name, *ended);
    } else {
      report_pass(name, seen);
    }
  }

  // Why a law does not hold of a trace: `stopped` when it gives no Bool, else it is false.
  struct How {
    std::optional<Diag> stopped;
  };
  // What breaks a law at its place number `at`; 0 is the start.
  struct Break : Diag {
    std::uint64_t at;
    bool is_false;
  };
  // A drawn start world, and the law with the parameters with which it stops there, when it does.
  struct Drawn {
    World world;
    std::optional<Bound> stops_with;
  };

  // Trace `i` of a law: what breaks it there, or what stopped the trace.
  std::optional<Diag> trace(std::size_t law, std::uint64_t i, Digest& seen) {
    const LawDef& def = laws[law];
    try {
      Rng rng{seed_for(config_.seed, def.name, i)};
      std::optional<Drawn> drawn;
      if (i % 2 == 1) drawn = lawful_world(rng, law);
      const Runs runs = this->runs(rng, law, i, drawn ? std::optional{drawn->world} : std::nullopt);
      std::vector<Bound> bounds;
      if (drawn && drawn->stops_with) {
        bounds.push_back(*drawn->stops_with);
      } else {
        for (auto set = sets(def); set > 0; --set) bounds.push_back(bind(def, def.mentions, runs.first, rng));
      }
      see(runs.first, seen);
      if (runs.second) see(*runs.second, seen);
      for (const Bound& bound : bounds) {
        if (bound.drawn) seen.add(bound.drawn());
      }
      const bool assumed = drawn && std::ranges::find(def.starts_under, law) != def.starts_under.end();
      std::optional<Break> worst;
      for (const Bound& bound : bounds) {
        std::optional<Break> broke = shortest_break(def, bound, runs);
        // The start was drawn before the law's other parameters. Where one set of them refutes it, that world was never
        // allowed, and nothing that came of it counts.
        if (assumed && broke && broke->is_false && broke->at == 0) return std::nullopt;
        if (broke && (!worst || weight(*broke) > weight(*worst))) worst = std::move(broke);
      }
      if (worst) return static_cast<const Diag&>(*worst);
      // Of a trace that stopped nothing more is known.
      return runs.first.stopped || !runs.second ? runs.first.stopped : runs.second->stopped;
    } catch (...) {
      return current_diag();
    }
  }

  // The steps of a run, then its last world.
  void see(const Walk& walk, Digest& seen) const {
    for (const auto& step : walk.trace(walk.steps.size()).steps) seen.add(show(step) + "\n");
    seen.add(world_lines(walk.worlds.back()));
  }

  // The law at every place, the start included: on every prefix of a run, or of two as far as they had come after each
  // turn. Of those that break it the heaviest, then the first.
  std::optional<Break> shortest_break(const LawDef& def, const Bound& bound, const Runs& runs) {
    const Walk& first = runs.first;
    if (def.whole_decides && !ask(def, bound, first.trace(first.steps.size()), {})) return std::nullopt;
    const std::size_t places = runs.second ? runs.ends.size() : first.steps.size() + 1;
    return heaviest(places, [&](std::uint64_t at) -> std::optional<Break> {
      const std::optional<How> how =
          runs.second ? ask(def, bound, first.trace(runs.ends[at].first), runs.second->trace(runs.ends[at].second))
                      : ask(def, bound, first.trace(at), {});
      if (!how) return std::nullopt;
      if (how->stopped) return Break{*how->stopped, at, false};
      return Break{Diag{"F-LAW", "law " + def.name + " is false after " + std::to_string(at) + " step(s)"}, at, true};
    });
  }

  // Without another parameter there is one way to ask.
  static std::uint64_t sets(const LawDef& def) {
    return def.has_params ? kSets : 1;
  }

  // One set of the law's other parameters, drawn with one world of the walk in reach and the call that led there.
  // `mentions` are those of the law that is checked, also where `def` only narrows its starts.
  Bound bind(const LawDef& def, const MentionsT& mentions, const Walk& walk, Rng& rng) {
    SightsT there;
    if (def.has_params) {
      const auto at = rng.below(walk.worlds.size());
      there.see([&](SeenT& seen) {
        if (at > 0) {
          const Event& event = walk.steps[at - 1].event;
          rules.at(event.rule).see(event, seen);
        }
        see_world(walk.worlds[at], seen);
      });
    }
    SightsT drawn;
    budget::refill();
    return def.bind(GenT{rng, mentions, there, drawn});
  }

  // Why the law does not hold of a trace and the one beside it.
  std::optional<How> ask(const LawDef& def, const Bound& bound, const Trace<World>& trace, const Trace<World>& beside) {
    budget::refill();
    try {
      Machine m;
      if (bound.holds(m, trace, beside)) return std::nullopt;
      return How{};
    } catch (const Failure& f) {
      return How{Diag{"F-LAW", "the law " + def.name + " failed with " + f.name + " instead of giving a Bool"}};
    } catch (...) {
      return How{current_diag()};
    }
  }

  // A world drawn from the states' declared types on which none of the laws the starts of `law` are under is false,
  // if 200 tries find one. Only a clean `false` says no: where the law itself stops, it is judged on that world with
  // those parameters.
  std::optional<Drawn> lawful_world(Rng& rng, std::size_t law) {
    const MentionsT& mentions = laws[law].mentions;
    SightsT initial;
    initial.see([&](SeenT& seen) { see_world(Machine{}.world, seen); });
    for (int tries = 0; tries < 200; ++tries) {
      Rng own(rng.next());
      SightsT states;
      Drawn drawn{draw_world(GenT{own, mentions, initial, states}, tries == 0), {}};
      const Walk walk{{}, {drawn.world}};
      bool lawful = true;
      for (const std::size_t under : laws[law].starts_under) {
        for (auto set = sets(laws[under]); lawful && set > 0; --set) {
          const Bound bound = bind(laws[under], mentions, walk, own);
          const std::optional<How> how = ask(laws[under], bound, walk.trace(0), {});
          lawful = !how || how->stopped;
          if (how && how->stopped && under == law && !drawn.stops_with) drawn.stops_with = bound;
        }
        if (!lawful) break;
      }
      if (lawful) return drawn;
    }
    return std::nullopt;
  }

  std::uint64_t next_check_ = 0;
  std::map<int, RunT> ends_;
};

}  // namespace rt::test
