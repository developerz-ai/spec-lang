// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Runs every check of a program as `spec-lang test` does and prints one JSON line per check:
// {"check": "<name>", "status": "pass" | "fail" | "blocked"}, and what a passing one saw as "digest".
// A `@cases` row, a test (its `@given` world, then its steps), a property (generated arguments), a law
// (random traces, or generated arguments where it is over values).
#ifndef RT_SUITE_HPP
#define RT_SUITE_HPP

#include <algorithm>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include "rt/budget.hpp"
#include "rt/contract.hpp"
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
// 1 when a check fails or is blocked by anything but a foreign body, 2 for options that are none. With `hides` a failure does not say what it saw: a value in it may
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

// Makes a call that a trace draws, unless the rule's own `@pre` rules it out: then nothing happens, and it is false.
bool make(const Event& event, Thunk<void> call);

// One thing that happens in a trace. Where nothing waits there are calls alone.
struct Choice {
  // A call; the n-th of what is `ready`, comes `again` or is `due` next; so many nanoseconds that pass; the process stops.
  enum class Kind { call, ready, again, due, advance, crash };
  Kind kind = Kind::call;
  Event event = {};
  Int n = {};
  // Where the numbers begin that say which of several comes first while it happens.
  std::uint64_t order = 0;
};

// What a call was given stands in for what was drawn: the first of `given` that is a value of the parameter leaves it.
template <class T, class Ok>
void take(std::vector<Dyn>& given, T& drawn, const Ok& conforms) {
  const auto found = std::ranges::find_if(given, [&](const Dyn& x) {
    const T* value = x.get_if<T>();
    return value != nullptr && conforms(*value);
  });
  if (found == given.end()) return;
  drawn = found->template as<T>();
  given.erase(found);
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
// A trace that has so many steps gets no further choice.
inline constexpr std::size_t kLong = 2'000;
// How often there are as many traces again, as long as a rule was called in vain.
inline constexpr std::uint64_t kRounds = 4;

template <class Machine, class World, class Typed>
class Suite {
 public:
  using MachineT = Machine;
  using WorldT = World;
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
    // A call in this world. What it takes from its owner is drawn first.
    std::function<Event(GenT, const World&)> draw = {};
    std::function<Reply(Machine&, const Event&)> call = {};
    // Shows every value the arguments of a call hold.
    std::function<void(const Event&, SeenT&)> see = {};
    // Of a rule that takes values from their owners: whether this world has as many as it wants, and whether it has
    // those of a call that was made in another.
    std::function<bool(const World&)> callable = {};
    std::function<bool(const World&, const Event&)> owned = {};
  };
  // A law with its parameters besides its traces drawn: whether it holds on a trace and the one beside it, which is empty
  // where the law compares no two, and the lines that name what was drawn (empty when it has no such parameter).
  struct Bound {
    std::function<bool(Machine&, const Trace<World>&, const Trace<World>&)> holds;
    std::function<std::string()> drawn = {};
  };
  struct LawDef {
    std::string name;
    // `given` is what a call was given, for the parameters to take; empty but for a trace whose faults are planned.
    std::function<Bound(GenT, std::vector<Dyn>& given)> bind;
    std::vector<int> traced = {};
    std::vector<int> start = {};
    // Whether the law, when it holds of a trace, holds of every prefix of it. Any other is judged on each prefix.
    bool whole_decides = false;
    // The laws, by index, whose `false` on a drawn world keeps a trace of this one from starting there; this one is
    // among them when it is assumed there.
    std::vector<std::size_t> starts_under = {};
    // Whether it has parameters besides its traces.
    bool has_params = false;
    // The kinds of things that its rules are about, by the numbers of `things`.
    std::vector<int> things = {};
    // What the draws of its traces lean on.
    MentionsT mentions = {};
    // Whether it says `eventually` or `within`: then it is asked of a whole trace and of what comes after it.
    bool ahead = false;
    // The longest `within`, in nanoseconds; empty where it says `eventually` too, or a length that only a trace gives.
    std::optional<Int> longest = {};
    // The world where each of its traces starts, when it says one: then nothing is drawn for a start.
    Given given = {};
  };

  explicit Suite(const Config& config) : config_(config) {}
  virtual ~Suite() = default;

  // A start world: `whole`, or with some states as they are in the initial one.
  std::function<World(GenT, bool)> draw_world;
  // Shows every value a world holds, a state after the other.
  std::function<void(const World&, SeenT&)> see_world;
  // What the devices have changed by the time of a drawn call: of each register that can be read, every other time, any
  // word.
  std::function<void(World&, GenT)> registers = {};
  // The things of a kind that key a state of a world, a state after the other; empty where no law is about any.
  std::function<std::vector<Dyn>(const World&, int)> things = {};
  // `<state> = <value>` for each state, in order.
  std::function<std::string(const World&)> world_lines;
  std::map<int, RuleDriver> rules;
  std::vector<LawDef> laws;

  // ---- tests ----

  // One run of a test: its `@given` world, then its steps.
  RunT run(const Given& given, const Steps& steps) {
    std::unique_ptr<Machine> machine;
    if (auto none = stand(machine, given)) return RunT{{}, *std::move(none)};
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

  // `@given(test)`: this machine goes on from the end of another test, which is run once and remembered. `own`: the
  // handlers whose pretends the `@given` names.
  void starts_from(Machine& m, const std::vector<int>& own, int test, const char* name, const Given& given,
                   const Steps& steps) {
    const Machine& end = end_of(test, name, given, steps);
    if (!take_over(m, end, own)) throw differ(name);
    m.world = end.world;
    // Where something waits, that goes on too, and the seed with it.
    if constexpr (requires { m.kernel; }) m.kernel = end.kernel;
    if constexpr (requires { m.between; }) m.between.goes_on = true;
  }

  // The same behind another item: `join` puts the end of that test over the world that stands, and fails where an item
  // before says otherwise.
  template <class Join>
  void joins(Machine& m, const std::vector<int>& own, int test, const char* name, const Given& given,
             const Steps& steps, const Join& join) {
    const Machine& end = end_of(test, name, given, steps);
    if (!take_over(m, end, own)) throw differ(name);
    try {
      join(end);
    } catch (const Failure&) {
      throw differ(name);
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
    calls_.clear();
    Digest seen;
    if (const auto none = no_start(index)) return settle(laws[index].name, none, seen);
    const auto breaks = [&](std::uint64_t from, std::uint64_t traces, Digest& lines) {
      return heaviest(traces, [&](std::uint64_t i) { return trace(index, from + i, lines); });
    };
    const std::uint64_t all = config_.traces + planned(index);
    std::optional<Diag> broke = breaks(0, all, seen);
    // Where every call of a rule was refused, the law was not asked what it is for. The digest has none of what comes now.
    Digest unheard;
    for (std::uint64_t round = 0; round < kRounds && !broke && in_vain(laws[index]); ++round) {
      broke = breaks(all + round * config_.traces, config_.traces, unheard);
    }
    settle(laws[index].name, broke, seen);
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
        std::vector<Dyn> given;
        const Bound bound = def.bind(GenT{rng, def.mentions, nothing, drawn}, given);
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
    std::vector<Called> steps = {};
    std::vector<World> worlds = {};
    // Why what came after the last step has no reply. The steps before it are a trace all the same.
    std::optional<Diag> stopped = {};
    Tail<World> tail = {};

    Walk() = default;
    explicit Walk(World start, Int at = {}) {
      reach(std::move(start), at);
    }
    // The world after the last step, or the start.
    void reach(World world, Int at) {
      if constexpr (requires { world.moment; }) world.moment = {at, worlds.size()};
      worlds.push_back(std::move(world));
    }
    Trace<World> trace(std::size_t n) const {
      Trace<World> t;
      for (std::size_t i = 0; i < n && i < steps.size(); ++i) {
        t.steps.push_back(Step<World>{steps[i].event, steps[i].reply, worlds[i], worlds[i + 1], steps[i].at});
      }
      for (std::size_t i = 0; i < worlds.size() && i < n + 1; ++i) t.states.push_back(worlds[i]);
      t.tail = tail;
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

  // What a trace of a law came to: its runs, and the law with each set of its other parameters.
  struct Asked {
    Runs runs;
    std::vector<Bound> bounds = {};
    // It began in a drawn world, which the law itself was assumed to hold of.
    bool assumed = false;
  };

  // The traces of a law whose faults are planned are counted behind the drawn ones: how many there are, and the one at
  // `at` among them, which is trace `i`.
  virtual std::uint64_t planned([[maybe_unused]] std::size_t law) {
    return 0;
  }
  virtual Asked plan([[maybe_unused]] std::size_t law, [[maybe_unused]] std::uint64_t at,
                     [[maybe_unused]] std::uint64_t i) {
    stop("E-RUNTIME", "a trace whose faults nobody planned");
  }

  // What a machine is told before a test begins.
  virtual void prepare(Machine&) const {}
  // The run of a task that is under way where the traces of a law start, and whose steps they cannot have.
  virtual std::optional<Diag> stranger([[maybe_unused]] const Machine& m, [[maybe_unused]] std::size_t law) const {
    return std::nullopt;
  }
  // Puts a fresh machine where trace `i` of a law begins: at its `@given`, at `start`, or where random calls lead.
  virtual void to_start(Machine& m, Rng& rng, std::size_t law, [[maybe_unused]] std::uint64_t i,
                        const std::optional<World>& start) {
    const LawDef& def = laws[law];
    budget::refill();
    if (def.given) {
      def.given(*this, m);
    } else if (start) {
      m.world = *start;
    } else {
      for (auto calls = leading(rng, def); calls > 0; --calls) {
        const auto e = random_event(m, rng, def, def.start);
        if (!e) break;
        make(*e, [&] { static_cast<void>(rules.at(e->rule).call(m, *e)); });
      }
    }
  }
  // What happens next in a trace of a law, a close one or any other; empty when nothing can.
  virtual std::optional<Choice> next(Machine& m, Rng& rng, std::size_t law, Close* close) {
    std::optional<Event> event = random_event(m, rng, laws[law], close ? close->rules() : laws[law].traced, close);
    return event ? std::optional{Choice{.event = *std::move(event)}} : std::nullopt;
  }
  // It happens, and `rng` gives the orders. False when it is not possible here.
  virtual bool does(Machine& m, Walk& walk, const Choice& choice, [[maybe_unused]] Rng& rng) {
    const Event& event = choice.event;
    if (!has_owned(m.world, event)) return false;
    return make(event, [&] {
      walk.steps.push_back({event, rules.at(event.rule).call(m, event)});
      walk.reach(m.world, {});
    });
  }
  // For as long as it lives, what happens in a machine that has more than calls is a step of the trace.
  struct Watching {
    Watching() = default;
    virtual ~Watching() = default;
    Watching(const Watching&) = delete;
    Watching& operator=(const Watching&) = delete;
  };
  virtual std::unique_ptr<Watching> watching(Machine&, Walk&, std::size_t /*law*/) const {
    return nullptr;
  }
  // Whether somebody owns each value that a call hands on.
  bool has_owned(const World& world, const Event& event) const {
    const auto& owned = rules.at(event.rule).owned;
    return !owned || owned(world, event);
  }
  // What trace `i` of a law has behind its start: so many choices at most, and none where nothing can happen.
  void choose(Machine& m, Walk& walk, Rng& rng, std::size_t law, std::uint64_t i, std::uint64_t most) {
    std::optional<Close> close = Close::draw(rng, laws[law].traced, laws[law].things, i);
    const auto watched = watching(m, walk, law);
    try {
      for (; most > 0 && walk.steps.size() < kLong; --most) {
        const std::optional<Choice> choice = next(m, rng, law, close ? &*close : nullptr);
        if (!choice) return;
        does(m, walk, *choice, rng);
      }
    } catch (...) {
      walk.stopped = current_diag();
    }
  }
  // What comes after the last step. Here nothing does.
  virtual void look_ahead([[maybe_unused]] Machine& m, Walk& walk, [[maybe_unused]] std::size_t law) {
    walk.tail.rest = true;
  }
  void watch_end(Machine& m, Walk& walk, std::size_t law) {
    if (!laws[law].ahead || walk.stopped) return;
    try {
      look_ahead(m, walk, law);
    } catch (...) {
      walk.stopped = current_diag();
    }
  }
  // When the machine is, in nanoseconds since the world began.
  static Int when([[maybe_unused]] const Machine& m) {
    if constexpr (requires { m.now(); }) {
      return m.now().n;
    } else {
      return {};
    }
  }
  // Trace `i` of a law.
  Walk generate(Rng& rng, std::size_t law, std::uint64_t i, const std::optional<World>& start) {
    Machine m;
    to_start(m, rng, law, i, start);
    Walk walk{m.world, when(m)};
    // What a law asks of the time after a trace is asked of a short one too.
    choose(m, walk, rng, law, i, laws[law].ahead ? rng.below(config_.steps + 1) : config_.steps);
    watch_end(m, walk, law);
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
  // Those of the rules that can be called in a world: it has as many owned values as they want.
  std::vector<int> callable(const World& world, std::vector<int> from) const {
    std::erase_if(from, [&](int rule) {
      const auto& enough = rules.at(rule).callable;
      return enough && !enough(world);
    });
    return from;
  }
  // A call of one of the rules, where any can be called.
  // By the time it is made the devices may have changed. In a close trace it is about what this one is about.
  std::optional<Event> random_event(Machine& m, Rng& rng, const LawDef& def, const std::vector<int>& from,
                                    Close* close = nullptr) {
    const std::vector<int> can = callable(m.world, from);
    if (can.empty()) return std::nullopt;
    const int rule = can[rng.below(can.size())];
    SightsT there;
    there.see([&](SeenT& seen) { see_world(m.world, seen); });
    SightsT drawn;
    GenT gen{rng, def.mentions, there, drawn};
    if (close != nullptr && things) {
      gen.close = close;
      gen.keys = [&](int kind) {
        return things(m.world, kind);
      };
    }
    Event event = rules.at(rule).draw(gen, m.world);
    if (registers) {
      SightsT words;
      registers(m.world, GenT{rng, def.mentions, there, words});
    }
    return event;
  }

  // Without another parameter there is one way to ask.
  static std::uint64_t sets(const LawDef& def) {
    return def.has_params ? kSets : 1;
  }

  // One set of the law's other parameters, drawn with one world of the walk in reach and the call that led there.
  // `mentions` are those of the law that is checked, also where `def` only narrows its starts; `given` is for the
  // parameters to take in place of what is drawn.
  Bound bind(const LawDef& def, const MentionsT& mentions, const Walk& walk, Rng& rng, std::vector<Dyn> given = {}) {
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
    return def.bind(GenT{rng, mentions, there, drawn}, given);
  }

  const Config config_;

 private:
  // Thrown by a `@given` item that ends the test before its steps.
  struct GivenEnd {
    Diag diag;
  };

  // Whether every call of some rule that the law traces was refused.
  bool in_vain(const LawDef& def) const {
    return std::ranges::any_of(
        def.traced, [&](int rule) { return calls_.contains({rule, false}) && !calls_.contains({rule, true}); });
  }

  // Whether the check about to run is one of this shard's.
  bool mine() {
    return next_check_++ % config_.shards == config_.shard;
  }

  static RunT failed() {
    return RunT{{}, current_diag()};
  }

  // Makes the machine of a run and puts it in its start world; why there is none, if so.
  std::optional<Diag> stand(std::unique_ptr<Machine>& machine, const Given& given) {
    budget::refill();
    try {
      machine = std::make_unique<Machine>();
      prepare(*machine);
      if (given) given(*this, *machine);
      return std::nullopt;
    } catch (const GivenEnd& end) {
      return end.diag;
    } catch (...) {
      return current_diag();
    }
  }

  // Why no trace of a law can start at its `@given`, if so: there is no such world, a law that narrows the starts is
  // false of it, or something is under way there that is no part of the trace.
  std::optional<Diag> no_start(std::size_t law) {
    const LawDef& def = laws[law];
    if (!def.given) return std::nullopt;
    std::unique_ptr<Machine> machine;
    if (auto none = stand(machine, def.given)) return none;
    try {
      Rng rng{0};
      for (const std::size_t under : def.starts_under) {
        if (narrows(under, under == law, def.mentions, Walk{machine->world}, rng).refuses) {
          return Diag{"E-WORLD", "law " + laws[under].name + " is false of the world this `@given` makes"};
        }
      }
    } catch (...) {
      return current_diag();
    }
    return stranger(*machine, law);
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

  // What the handlers were told where that run ended goes on here, and what was still to go wrong; false where something
  // else was said here.
  bool take_over(Machine& m, const Machine& end, const std::vector<int>& own) {
    if constexpr (requires { m.take_over(end, end, own); }) {
      if (!began_) began_ = std::make_unique<Machine>();
      if (!m.take_over(end, *began_, own)) return false;
    }
    if constexpr (requires { m.between; }) {
      auto& stands = m.between.faults;
      const auto& left = end.between.faults;
      if (left == decltype(m.between.faults){} || left == stands) return true;
      if (stands != decltype(m.between.faults){}) return false;
      stands = left;
    }
    return true;
  }
  static GivenEnd differ(const char* name) {
    const char* why = " and an item of the `@given` before it leave different worlds";
    return GivenEnd{Diag{"E-WORLD", std::string{"`"} + name + "`" + why}};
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

  // Why a law does not hold of a trace: `stopped` when it gives no Bool; `open` when what it asks may still come, which
  // does not break it and does not say that it holds; else it is false.
  struct How {
    std::optional<Diag> stopped = {};
    bool open = false;
    bool is_false() const {
      return !stopped && !open;
    }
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

  Asked draw_trace(std::size_t law, std::uint64_t i) {
    const LawDef& def = laws[law];
    Rng rng{seed_for(config_.seed, def.name, i)};
    std::optional<Drawn> drawn;
    if (!def.given && i % 2 == 1) drawn = lawful_world(rng, law);
    Asked asked{this->runs(rng, law, i, drawn ? std::optional{drawn->world} : std::nullopt)};
    asked.assumed = drawn && std::ranges::find(def.starts_under, law) != def.starts_under.end();
    if (drawn && drawn->stops_with) {
      asked.bounds.push_back(*drawn->stops_with);
    } else {
      for (auto set = sets(def); set > 0; --set) asked.bounds.push_back(bind(def, def.mentions, asked.runs.first, rng));
    }
    return asked;
  }

  // Trace `i` of a law: what breaks it there, or what stopped the trace.
  std::optional<Diag> trace(std::size_t law, std::uint64_t i, Digest& seen) {
    const LawDef& def = laws[law];
    try {
      const bool is_planned = i >= config_.traces && i - config_.traces < planned(law);
      const auto [runs, bounds, assumed] = is_planned ? plan(law, i - config_.traces, i) : draw_trace(law, i);
      see(runs.first, seen);
      if (runs.second) see(*runs.second, seen);
      for (const Bound& bound : bounds) {
        if (bound.drawn) seen.add(bound.drawn());
      }
      std::optional<Break> worst;
      bool open = false;
      for (const Bound& bound : bounds) {
        std::optional<Break> broke =
            def.ahead ? break_ahead(def, bound, runs.first, open) : shortest_break(def, bound, runs);
        // The start was drawn before the law's other parameters. Where one set of them refutes it, that world was never
        // allowed, and nothing that came of it counts.
        if (assumed && broke && broke->is_false && broke->at == 0) return std::nullopt;
        if (broke && (!worst || weight(*broke) > weight(*worst))) worst = std::move(broke);
      }
      if (worst) return static_cast<const Diag&>(*worst);
      for (const Called& step : runs.first.steps) calls_.emplace(step.event.rule, step.reply.ok());
      if (runs.second) {
        for (const Called& step : runs.second->steps) calls_.emplace(step.event.rule, step.reply.ok());
      }
      // Of a trace that stopped nothing more is known.
      if (runs.first.stopped) return runs.first.stopped;
      if (runs.second && runs.second->stopped) return runs.second->stopped;
      if (!open) return std::nullopt;
      return Diag{"F-BLOCKED",
                  "what law " + def.name + " asks of the time after a trace is neither shown nor ruled out"};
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

  // What breaks a law that asks what comes after its trace: it is asked of all of it, for what comes after a prefix was
  // not watched. `open` once that is not known.
  std::optional<Break> break_ahead(const LawDef& def, const Bound& bound, const Walk& walk, bool& open) {
    const std::size_t at = walk.steps.size();
    const std::optional<How> how = ask(def, bound, walk.trace(at), {});
    if (how && how->open) open = true;
    if (!how || how->open) return std::nullopt;
    if (how->stopped) return Break{*how->stopped, at, false};
    return Break{Diag{"F-LAW", "law " + def.name + " is false of a trace of " + std::to_string(at) + " step(s)"}, at,
                 true};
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
    } catch (const Open&) {
      return How{.open = true};
    } catch (...) {
      return How{current_diag()};
    }
  }

  // What a law that narrows the starts of another, whose `mentions` these are, says of a world.
  struct Narrowed {
    // It is false there. Only a clean `false` says no.
    bool refuses = false;
    // The law with the first parameters with which it stops there.
    std::optional<Bound> stops_with = {};
  };
  // It is asked of the start of `walk`, with each set of its other parameters. One that is not the law that is checked,
  // `own`, and has a parameter no value is drawn of is red by its own check: it says nothing here.
  Narrowed narrows(std::size_t under, bool own, const MentionsT& mentions, const Walk& walk, Rng& rng) {
    Narrowed said;
    for (auto set = sets(laws[under]); !said.refuses && set > 0; --set) {
      std::optional<Bound> drawn;
      try {
        drawn = bind(laws[under], mentions, walk, rng);
      } catch (...) {
        if (own) throw;
        return said;
      }
      const Bound& bound = *drawn;
      const std::optional<How> how = ask(laws[under], bound, walk.trace(0), {});
      said.refuses = how && how->is_false();
      if (how && how->stopped && !said.stops_with) said.stops_with = bound;
    }
    return said;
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
      const Walk walk{drawn.world};
      bool lawful = true;
      for (const std::size_t under : laws[law].starts_under) {
        Narrowed said = narrows(under, under == law, mentions, walk, own);
        lawful = !said.refuses;
        if (!lawful) break;
        // Where the law itself stops, it is judged on that world with those parameters.
        if (under == law) drawn.stops_with = std::move(said.stops_with);
      }
      if (lawful) return drawn;
    }
    return std::nullopt;
  }

  std::uint64_t next_check_ = 0;
  // What came of the calls in the traces of a law that count: the rule, and whether one was accepted.
  std::set<std::pair<int, bool>> calls_;
  std::map<int, RunT> ends_;
  // As every run begins.
  std::unique_ptr<Machine> began_;
};

}  // namespace rt::test

#endif  // RT_SUITE_HPP
