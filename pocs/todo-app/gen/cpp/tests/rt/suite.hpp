// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Runs every check of a program as `spec-lang test` does and prints one JSON line per check:
// {"check": "<name>", "status": "pass" | "fail" | "blocked"}, and what a passing one saw as "digest".
// A `@cases` row, a test (its `@given` world, then its steps), a property (generated arguments), a law
// (random traces).
#pragma once

#include <algorithm>
#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <variant>
#include <vector>

#include "rt/budget.hpp"
#include "rt/digest.hpp"
#include "rt/random.hpp"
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
// 1 when a check failed, 2 for options that are none.
int run_checks(int argc, char** argv, const std::function<void(const Config&)>& checks);

// Why a check did not pass, with the toolchain's diagnostic code.
struct Diag {
  std::string code;
  std::string message;
};

// The exception being handled, as a diagnostic. Call only inside a catch block.
Diag current_diag();

// How a step or a `@cases` row went: its value or its refusal as text, and whether it is the expected one.
struct Answer {
  std::string reply;
  bool holds = false;
  std::string wanted;
};

// `subject` evaluated, then `wanted`: the same value.
template <class F, class G>
Answer gives(F&& subject, G&& wanted) {
  using T = std::decay_t<std::invoke_result_t<G>>;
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

// `subject` evaluated, then `wanted`, a Failure: refused with its name and, where it has data, its data.
template <class F, class G>
Answer refuses(F&& subject, G&& wanted) {
  std::optional<Failure> got;
  Answer answer;
  try {
    subject();
    answer.reply = "a value";
  } catch (const Failure& refusal) {
    got = refusal;
    answer.reply = str(refusal);
  }
  const Failure want = wanted();
  answer.wanted = str(want);
  answer.holds = got && got->name == want.name && (want.data.empty() || got->data == want.data);
  return answer;
}

// A test's `->` step: what it replied is part of the run, and another reply than the expected one ends it.
void step(const Answer& answer);
// A parameter of the test being run.
template <class T>
void argument(const char* name, const T& value) {
  record(line(name, value));
}

// The lines printed: a check that passed with the digest of what it saw, or one that did not.
void report_pass(const std::string& check, const Digest& seen);
void report(const std::string& check, const char* status, const Diag& diag);

// How one run of a test ended, and what it saw.
template <class World>
struct Run {
  enum class Kind { Pass, Fail, Blocked } kind;
  World world = {};
  Diag diag = {};
  std::string lines = {};
};

// What one draw needs: the generator, and the pools of values already in a world.
template <class Pools>
struct Gen {
  Rng& rng;
  const Pools& pools;
  // How deep values of recursive types may still nest here: at 0 a sum is one of its lowest variants, and a
  // collection that could hold another is empty.
  int left = 5;
  // Inside a value of a recursive type.
  void enter() {
    left = std::max(left - 1, 0);
  }
};

template <class Machine, class World, class Pools>
class Suite {
 public:
  using RunT = Run<World>;
  using GenT = Gen<Pools>;
  // Builds the world a test starts from; empty for the initial one.
  using Given = std::function<void(Suite&, Machine&)>;
  using Steps = std::function<void(Machine&)>;

  struct RuleDriver {
    std::function<Event(GenT)> draw;
    std::function<Reply(Machine&, const Event&)> call;
  };
  // A law with its parameters besides the trace drawn: whether it holds on a trace, and the lines that name
  // what was drawn (empty when it has no such parameter).
  struct Bound {
    std::function<bool(Machine&, const Trace<World>&)> holds;
    std::function<std::string()> drawn = {};
  };
  struct LawDef {
    std::string name;
    std::function<Bound(GenT)> bind;
    std::vector<int> traced;
    std::vector<int> start;
  };

  explicit Suite(const Config& config) : config_(config) {}

  std::function<World(GenT)> draw_world;
  // `<state> = <value>` for each state, in order.
  std::function<std::string(const World&)> world_lines;
  std::map<int, RuleDriver> rules;
  std::vector<LawDef> laws;

  // ---- tests ----

  // One run of a test: its `@given` world, then its steps.
  RunT run(const Given& given, const Steps& steps) {
    std::optional<Machine> machine;
    budget::refill();
    try {
      machine.emplace();
      if (given) given(*this, *machine);
    } catch (const GivenEnd& end) {
      return end.run;
    } catch (...) {
      return failed();
    }
    // A parent's run took turns of the same count.
    budget::refill();
    std::string lines;
    try {
      const Recording on{lines};
      steps(*machine);
    } catch (const Blocked& b) {
      return RunT{RunT::Kind::Blocked, {}, Diag{b.code, b.message}};
    } catch (const Failure& f) {
      return RunT{RunT::Kind::Fail, {}, Diag{"F-TEST", "this step was refused: " + show(f)}};
    } catch (...) {
      return failed();
    }
    lines += world_lines(machine->world);
    return RunT{RunT::Kind::Pass, std::move(machine->world), {}, std::move(lines)};
  }

  // `@given(test)`: the end world of another test, run once and remembered.
  World end_world(int test, const char* name, const Given& given, const Steps& steps) {
    const RunT& r = remembered(test, given, steps);
    if (r.kind == RunT::Kind::Pass) return r.world;
    if (r.kind == RunT::Kind::Blocked && r.diag.code == "B-FOREIGN") {
      throw GivenEnd{RunT{RunT::Kind::Blocked,
                          {},
                          Diag{"B-FOREIGN", std::string{"blocked by "} + name + ", which reached a foreign body"}}};
    }
    throw GivenEnd{RunT{RunT::Kind::Blocked, {}, Diag{"F-BLOCKED", std::string{"blocked by "} + name}}};
  }

  // A test without parameters, as a check.
  void test(const std::string& name, int id, const Given& given, const Steps& steps) {
    if (mine()) settle(name, remembered(id, given, steps));
  }

  // A `@cases` row on a fn.
  void case_fn(const std::string& name, const std::function<Answer(Machine&)>& row) {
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
  void case_test(const std::string& name, const Given& given, const std::function<Answer(Machine&)>& row) {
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

  // A property: `draw` gives each run's steps, their arguments drawn from the run's own seed; the lowest run that
  // does not pass decides.
  void property(const std::string& name, const std::string& decl, const Given& given,
                const std::function<Steps(GenT)>& draw) {
    if (!mine()) return;
    Digest seen;
    for (std::uint64_t i = 0; i < config_.runs; ++i) {
      Rng rng{seed_for(config_.seed, decl, i)};
      const Pools pools{};
      RunT r{RunT::Kind::Pass};
      try {
        budget::refill();
        r = run(given, draw(GenT{rng, pools}));
      } catch (...) {
        r = failed();
      }
      if (r.kind != RunT::Kind::Pass) {
        r.diag.message += " (run " + std::to_string(i) + ")";
        settle(name, r);
        return;
      }
      seen.add(r.lines);
    }
    report_pass(name, seen);
  }

  // A law: every trace must hold; the lowest trace that does not decides.
  void law(std::size_t index) {
    if (!mine()) return;
    const LawDef& def = laws[index];
    Digest seen;
    for (std::uint64_t i = 0; i < config_.traces; ++i) {
      if (const auto broken = trace(def, i, seen)) {
        report(def.name, broken->code == "B-FOREIGN" ? "blocked" : "fail", *broken);
        return;
      }
    }
    report_pass(def.name, seen);
  }

 private:
  // Thrown by a `@given` item that ends the test before its steps.
  struct GivenEnd {
    RunT run;
  };

  // One executed trace: its steps, and the start world followed by the world after each step.
  struct Walk {
    std::vector<std::pair<Event, Reply>> steps;
    std::vector<World> worlds;
    Trace<World> trace(std::size_t n) const {
      Trace<World> t;
      for (std::size_t i = 0; i < n && i < steps.size(); ++i) {
        t.steps.push_back(Step<World>{steps[i].first, steps[i].second, worlds[i], worlds[i + 1]});
      }
      for (std::size_t i = 0; i < worlds.size() && i < n + 1; ++i) t.states.push_back(worlds[i]);
      return t;
    }
  };

  // Whether the check about to run is one of this shard's.
  bool mine() {
    return next_check_++ % config_.shards == config_.shard;
  }

  static RunT failed() {
    return RunT{RunT::Kind::Fail, {}, current_diag()};
  }

  const RunT& remembered(int test, const Given& given, const Steps& steps) {
    const auto found = ends_.find(test);
    return found != ends_.end() ? found->second : ends_.emplace(test, run(given, steps)).first->second;
  }

  static void expect_row(const Answer& answer) {
    if (!answer.holds) throw Stop{"F-CASE", "the case gave " + answer.reply + ", expected " + answer.wanted};
  }

  void settle(const std::string& name, const RunT& r) {
    if (r.kind == RunT::Kind::Pass) {
      Digest seen;
      seen.add(r.lines);
      report_pass(name, seen);
      return;
    }
    const bool blocked = r.kind == RunT::Kind::Blocked || r.diag.code == "F-BLOCKED" || r.diag.code == "B-FOREIGN";
    report(name, blocked ? "blocked" : "fail", r.diag);
  }

  // Trace `i` of a law: nothing when the law holds on it.
  std::optional<Diag> trace(const LawDef& def, std::uint64_t i, Digest& seen) {
    try {
      Rng rng{seed_for(config_.seed, def.name, i)};
      std::optional<World> start;
      if (i % 2 == 1) start = lawful_world(rng);
      const bool drawn = start.has_value();
      const Walk walk = generate(rng, def.traced, def.start, std::move(start));
      const Bound bound = bind(def, walk.worlds, rng);
      const Trace<World> whole = walk.trace(walk.steps.size());
      auto broken = verdict(def, bound, whole);
      if (broken && broken->code == kFalse) {
        // A start its own parameters refute was never allowed for them: the trace says nothing.
        const bool lawful = !drawn || !verdict(def, bound, walk.trace(0));
        broken = lawful ? std::optional{Diag{"F-LAW", "law " + def.name + " is false on trace " + std::to_string(i)}}
                        : std::nullopt;
      }
      for (const auto& step : whole.steps) seen.add(show(step) + "\n");
      seen.add(world_lines(walk.worlds.back()));
      if (bound.drawn) seen.add(bound.drawn());
      return broken;
    } catch (...) {
      return current_diag();
    }
  }

  // The law's other parameters, drawn with pools of every world given.
  Bound bind(const LawDef& def, const std::vector<World>& worlds, Rng& rng) {
    Pools pools{};
    for (const auto& w : worlds) pools.add(w);
    budget::refill();
    return def.bind(GenT{rng, pools});
  }

  // Nothing when the law holds; kFalse when it is false; else what broke it.
  static constexpr const char* kFalse = "F-LAW-FALSE";
  std::optional<Diag> verdict(const LawDef& def, const Bound& bound, const Trace<World>& trace) {
    budget::refill();
    try {
      Machine m;
      if (bound.holds(m, trace)) return std::nullopt;
      return Diag{kFalse, ""};
    } catch (const Failure& f) {
      return Diag{"F-LAW", "the law " + def.name + " failed with " + f.name + " instead of giving a Bool"};
    } catch (...) {
      return current_diag();
    }
  }

  // A world drawn from the states' declared types on which every law holds at the start, if 200 tries find one.
  std::optional<World> lawful_world(Rng& rng) {
    for (int tries = 0; tries < 200; ++tries) {
      const Pools none{};
      World w = draw_world(GenT{rng, none});
      const Walk walk{{}, {w}};
      bool lawful = true;
      for (const LawDef& def : laws) {
        const Bound bound = bind(def, walk.worlds, rng);
        if (verdict(def, bound, walk.trace(0))) {
          lawful = false;
          break;
        }
      }
      if (lawful) return w;
    }
    return std::nullopt;
  }

  Event random_event(Machine& m, Rng& rng, const std::vector<int>& from) {
    if (from.empty()) stop("E-GEN", "a trace with no rules");
    const int rule = from[rng.below(from.size())];
    Pools pools{};
    pools.add(m.world);
    return rules.at(rule).draw(GenT{rng, pools});
  }

  Walk generate(Rng& rng, const std::vector<int>& traced, const std::vector<int>& start_rules,
                std::optional<World> start) {
    budget::refill();
    Machine m;
    std::uint64_t prefix = 0;
    if (start) {
      m.world = std::move(*start);
    } else {
      prefix = rng.below(config_.prefix + 1);
    }
    for (; prefix > 0; --prefix) {
      const Event e = random_event(m, rng, start_rules);
      rules.at(e.rule).call(m, e);
    }
    Walk walk{{}, {m.world}};
    for (std::uint64_t i = 0; i < config_.steps; ++i) {
      Event e = random_event(m, rng, traced);
      Reply r = rules.at(e.rule).call(m, e);
      walk.steps.emplace_back(std::move(e), std::move(r));
      walk.worlds.push_back(m.world);
    }
    return walk;
  }

  Config config_;
  std::uint64_t next_check_ = 0;
  std::map<int, RunT> ends_;
};

}  // namespace rt::test
