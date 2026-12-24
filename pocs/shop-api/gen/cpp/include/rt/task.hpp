// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// Tasks: a pass over a run goes through the body of its task from the beginning, and a step that the run's journal has
// is not made again.
#ifndef RT_TASK_HPP
#define RT_TASK_HPP

#include <algorithm>
#include <cstddef>
#include <optional>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include "rt/outcome.hpp"
#include "rt/world.hpp"

namespace rt {

class Tasks;

// `@within`: how long an attempt may take, and what happens to one that needs longer: it makes no more steps and ends
// well, it fails with `Overrun`, or it goes on.
struct Within {
  enum class Over { stop, refuse, report };
  Time limit;
  Over over;
};

// What a start did: a run lives under this key now, one lived there already, or one had ended well with this reply.
struct Started {
  enum class Kind { began, joined, known };
  Kind kind;
  // The key, or the reply.
  Dyn of;
};

// One task: its runs, and what takes one from its start to its end.
class Task {
 public:
  using Args = std::vector<Dyn>;

  int rule;
  std::optional<Within> within;

  Task(int number, std::optional<Within> limit) : rule(number), within(limit) {}
  virtual ~Task() = default;

  // Fails when who calls may not.
  virtual void access(Tasks& ctx, const Args& args) const = 0;
  // The guards and the body.
  virtual Dyn body(Tasks& ctx, const Args& args) const = 0;
  virtual Started start(Tasks& ctx, const Args& args) const = 0;
  // The arguments of the run with this key, and when its attempt began.
  virtual std::optional<Args> args(const Tasks& ctx, const Dyn& key) const = 0;
  virtual std::optional<Time> since(const Tasks& ctx, const Dyn& key) const = 0;
  // Whether a run of it is under way: one that has not ended, whether it sleeps or not.
  virtual bool lives(const Tasks& ctx) const = 0;
  // Its attempt begins now.
  virtual void begin(Tasks& ctx, const Dyn& key) const = 0;
  // What its journal has at a path, and what it has there from now on.
  virtual std::optional<Dyn> noted(const Tasks& ctx, const Dyn& key, const List<Int>& path) const = 0;
  virtual void note(Tasks& ctx, const Dyn& key, const List<Int>& path, const Dyn& entry) const = 0;
  // It ended well.
  virtual void well(Tasks& ctx, const Dyn& key, const Dyn& reply) const = 0;
  // What a journal has at the call with this number for as long as the run it waits for has not ended.
  virtual Dyn waits(Tasks& ctx, Int site, const Dyn& key) const = 0;
  // A pass came to where it can only wait for these runs, and until then at most. True: nothing could end one of them.
  virtual bool hold(Tasks& ctx, const Dyn& key, const PassEnd& end) const = 0;
  // The run has ended so: who waited for it goes on.
  virtual void ended(Tasks& ctx, const Dyn& key, const Reply& reply) const = 0;
  // What a body may ask of the run that it is in.
  virtual Dyn facts(Tasks& ctx, const Dyn& key) const = 0;
  // An attempt failed with this error, as it is shown after `fail`; true when the run did, too.
  virtual bool failed(Tasks& ctx, const Dyn& key, const Text& error, const Text& shown, bool direct) const = 0;

  // ---- of a task that asks the outside, in an app ----

  // The number of the run with this key, and the key of the run with this number.
  virtual std::optional<Int> number(const Tasks& ctx, const Dyn& key) const = 0;
  virtual std::optional<Dyn> key(const Tasks& ctx, Int number) const = 0;
  // The key as `tasks.dead` has it.
  virtual Text said(Tasks& ctx, const Dyn& key) const = 0;
  // The run sleeps until then, or no more.
  virtual void sleep(Tasks& ctx, const Dyn& key, const std::optional<Time>& until) const = 0;
};

// A run: the number of its task's rule, and its own.
struct RunId {
  int task;
  Int number;
  friend bool operator==(const RunId&, const RunId&) = default;
};

// A call to the outside that is out, or that nobody makes yet.
struct Outgoing {
  RunId run;
  List<Int> step;
  // `http.call`.
  std::string name;
  std::vector<Dyn> args;
  // The number of the process that makes it.
  std::optional<Int> by = {};
  // The reply until the run has taken it: the value, or nothing where the call was lost.
  std::optional<std::optional<Dyn>> came = {};
};

// The calls to the outside of an app's world.
class Outside {
 public:
  // In the order in which the runs came to them.
  std::vector<Outgoing> calls = {};

  // Whether a pass over the run would come to nothing new: calls of it are out, and none has a reply.
  bool holds(const RunId& run) const;
  void begin(const RunId& run);
  // Takes the calls of the run out that it needs no more.
  void end();
  // The reply to the call that the run makes in this step. Without one the pass ends here; `may_step` is asked before a
  // call that is new is written down.
  std::optional<Dyn> reply(const List<Int>& step, const char* name, Thunk<std::vector<Dyn>> args, Thunk<void> may_step);
  // What the pass waits for so far: calls, by their places in `calls`, and until when the first `race` in which a branch
  // waits.
  struct Awaited {
    std::vector<std::size_t> calls = {};
    std::optional<Time> until = {};
  };
  Awaited awaited = {};

 private:
  std::optional<RunId> run_ = {};
  // How many calls there were when the pass began.
  std::size_t old_ = 0;
};

// Where in the body of a task a pass is: in one branch of it.
struct Strand {
  // How many new steps it may still make.
  enum class Left { any, one, none };

  const Task& task;
  const Dyn& key;
  Left left;
  // The number of a step and of a branch, for every block around this branch.
  List<Int> path = {};
  Int steps = {};
  Int looks = {};

  // The number of the next step.
  Int next() {
    const Int number = steps;
    steps = steps + 1_i;
    return number;
  }
  List<Int> at(Int number) const {
    List<Int> place = path;
    place.push_back(number);
    return place;
  }
};

// The machine of a program with tasks.
class Tasks : public Waiting {
 public:
  void begin(const Event& event) override;
  // A call of a task by a test: one attempt, to its end, and then everything that it causes.
  Dyn direct(int task, const Task::Args& args);
  // A task that a task calls: its steps are of the same run.
  template <class F>
  std::invoke_result_t<F> inlined(const F& body) {
    using T = std::invoke_result_t<F>;
    if constexpr (std::is_void_v<T>) {
      inline_one(body);
    } else {
      std::optional<T> value;
      inline_one([&] { value.emplace(body()); });
      return *std::move(value);
    }
  }

  // ---- of a pass, for the templates below ----

  // In a run.
  bool passing() const {
    return strand_ != nullptr;
  }
  Strand& here();
  // What `run.attempt`, `run.due` and `run.key` are here, by the record that the program has them in.
  template <class Facts>
  Facts facts() {
    return here().task.facts(*this, here().key).template as<Facts>();
  }
  // Takes one of the new steps that the pass may make, or ends it.
  void may_step();
  // `body` in a branch: what it throws goes through.
  void inside(Int block, Int branch, Strand::Left& left, Thunk<void> body);

  // The task of a rule's number; null for a rule that is none.
  virtual const Task* task(int rule) const = 0;

  // ---- of an app ----

  Outside outside;
  std::vector<Dyn> runnable() override;
  // A run that slept until its `race` was over is looked at, though its calls are still out.
  void do_first(const std::vector<Due>& due) override;
  // The key of a call's run, as `tasks.dead` has it.
  Text said(const Outgoing& call);
  // The reply to a call: its run sleeps no more.
  void arrive(Outgoing& call, std::optional<Dyn> came);

 protected:
  // Of a turn that goes on with a run of a task that asks the outside: which.
  virtual std::optional<RunId> run_of(const Dyn&) const {
    return std::nullopt;
  }

  // The start of a task from outside. It is a step of a trace when a kept reply answers it or it is refused.
  void start(int task, Thunk<Event> event);
  // Goes on with a run, and ends it when its attempt was the last.
  void go_on(int task, const Dyn& key);

 private:
  class Entered;
  // The end of an attempt, and the arguments of its run.
  struct Ended {
    Task::Args args;
    Reply reply;
  };

  void inline_one(Thunk<void> body);
  // A pass over the attempt of a run that makes at most `left` new steps; how it ended, when it did.
  std::optional<Ended> pass(const Task& task, const Dyn& key, Strand::Left left);
  // Whether the run ended with this end of an attempt.
  bool over(const Task& task, const Dyn& key, const Reply& reply, bool direct);
  Dyn attempt(const Task& task, const Task::Args& args);

  // The run whose end a call of a test waits for.
  struct Awaited {
    const Task& task;
    Dyn key;
    // The call began it: it is one attempt.
    bool direct;
    std::optional<Reply> end = {};

    bool is(const Task& other, const Dyn& that) const {
      return task.rule == other.rule && key == that;
    }
  };
  // Everything that waits runs, and then what is due happens, until that run has ended.
  Dyn await_end(Awaited run);

  Strand* strand_ = nullptr;
  std::optional<Awaited> awaited_ = {};
};

// ---- a task of a program ----

namespace detail {

template <class F>
struct Signature;
template <class T, class M, class... Ps>
struct Signature<T (*)(M&, Ps...)> {
  using Machine = M;
  using Result = T;
  static constexpr std::size_t arity = sizeof...(Ps);
  template <std::size_t I>
  using Param = std::decay_t<std::tuple_element_t<I, std::tuple<Ps...>>>;
};

template <class F>
struct TableOf;
template <class Key_, class Run_, class Kernel>
struct TableOf<Map<Key_, Run_> Kernel::*> {
  using Key = Key_;
  using Run = Run_;
};

}  // namespace detail

// A task by the parts of it that the program has: the states with its runs, the rules that begin and end them, and its
// own rule. Null where the program needs none: `Access` asks what a call from outside has to pass, `Facts` gives what a
// body asks of its run, `Hold` lets a run wait for others, and `Waits` and `Ended` are of a task that others wait for. Of
// one that asks the outside in an app `Said` gives the key as text, and `Sleep` lets a run sleep.
template <auto Runs, auto Start, auto Began, auto Note, auto Well, auto Failed, auto Body, auto Access = nullptr,
          auto Facts = nullptr, auto Hold = nullptr, auto Waits = nullptr, auto Ended = nullptr, auto Said = nullptr,
          auto Sleep = nullptr>
class TaskOf final : public Task {
  using M = typename detail::Signature<decltype(Body)>::Machine;
  using Entry = typename M::Entry;
  using Key = typename detail::TableOf<decltype(Runs)>::Key;
  using Run = typename detail::TableOf<decltype(Runs)>::Run;

 public:
  using Task::Task;

  void access(Tasks& ctx, const Args& args) const override {
    if constexpr (!std::is_null_pointer_v<decltype(Access)>) rt::run(Access, of(ctx), args);
  }
  Dyn body(Tasks& ctx, const Args& args) const override {
    return rt::run(Body, of(ctx), args);
  }
  Started start(Tasks& ctx, const Args& args) const override {
    const auto did = rt::run(Start, of(ctx), args).template as<typename detail::Signature<decltype(Start)>::Result>();
    if (const auto* began = std::get_if<0>(&did.alt)) return {Started::Kind::began, Dyn{began->key}};
    if (const auto* known = std::get_if<2>(&did.alt)) return {Started::Kind::known, Dyn{known->reply}};
    return {Started::Kind::joined, Dyn{std::get<1>(did.alt).key}};
  }
  std::optional<Args> args(const Tasks& ctx, const Dyn& key) const override {
    const Run* found = run(ctx, key);
    if (found == nullptr) return std::nullopt;
    if constexpr (detail::Signature<decltype(Body)>::arity == 0) {
      return Args{};
    } else if constexpr (detail::Signature<decltype(Body)>::arity == 1) {
      return Args{Dyn{found->args}};
    } else {
      return std::apply([](const auto&... each) { return Args{Dyn{each}...}; }, found->args);
    }
  }
  std::optional<Time> since(const Tasks& ctx, const Dyn& key) const override {
    const Run* found = run(ctx, key);
    return found != nullptr && found->began.has_value() ? std::optional{*found->began} : std::nullopt;
  }
  bool lives(const Tasks& ctx) const override {
    const auto& runs = static_cast<const M&>(ctx).kernel.*Runs;
    return std::ranges::any_of(runs, [](const auto& entry) { return entry.second.end.alt.index() == 0; });
  }
  void begin(Tasks& ctx, const Dyn& key) const override {
    Began(of(ctx), key.as<Key>());
  }
  std::optional<Dyn> noted(const Tasks& ctx, const Dyn& key, const List<Int>& path) const override {
    const Run* found = run(ctx, key);
    if (found == nullptr) return std::nullopt;
    const auto entry = found->journal.find(path);
    return entry == found->journal.end() ? std::nullopt : std::optional{Dyn{entry->second}};
  }
  void note(Tasks& ctx, const Dyn& key, const List<Int>& path, const Dyn& entry) const override {
    Note(of(ctx), key.as<Key>(), path, entry.as<Entry>());
  }
  void well(Tasks& ctx, const Dyn& key, const Dyn& reply) const override {
    rt::run(Well, of(ctx), {key, reply});
  }
  Dyn waits(Tasks& ctx, Int site, const Dyn& key) const override {
    if constexpr (std::is_null_pointer_v<decltype(Waits)>) {
      stop("E-RUNTIME", "a run that nobody was to wait for");
    } else {
      return Dyn{asked<Waits>(ctx, site, key.as<Key>())};
    }
  }
  bool hold(Tasks& ctx, const Dyn& key, const PassEnd& end) const override {
    if constexpr (std::is_null_pointer_v<decltype(Hold)>) {
      stop("E-RUNTIME", "a run that nobody thought could wait");
    } else {
      typename detail::Signature<decltype(Hold)>::template Param<1> on;
      for (const Dyn& run : end.on) on.push_back(run.as<typename decltype(on)::value_type>());
      return Hold(of(ctx), key.as<Key>(), on, end.until ? some(*end.until) : Option<Time>{});
    }
  }
  void ended(Tasks& ctx, const Dyn& key, const Reply& reply) const override {
    if constexpr (!std::is_null_pointer_v<decltype(Ended)>) {
      using Gave = typename detail::Signature<decltype(Ended)>::template Param<1>;
      const Gave gave =
          reply.ok() ? Gave::of(reply.value().as<typename Gave::Value>()) : Gave::refused(reply.failure());
      Ended(of(ctx), key.as<Key>(), gave);
    }
  }
  Dyn facts(Tasks& ctx, const Dyn& key) const override {
    if constexpr (std::is_null_pointer_v<decltype(Facts)>) {
      stop("E-RUNTIME", "a fact of a run that no kernel keeps");
    } else {
      return Dyn{asked<Facts>(ctx, key.as<Key>())};
    }
  }
  bool failed(Tasks& ctx, const Dyn& key, const Text& error, const Text& shown, bool direct) const override {
    return Failed(of(ctx), key.as<Key>(), error, shown, direct);
  }
  std::optional<Int> number(const Tasks& ctx, const Dyn& key) const override {
    const Run* found = run(ctx, key);
    return found == nullptr ? std::nullopt : std::optional{found->number};
  }
  std::optional<Dyn> key(const Tasks& ctx, Int number) const override {
    for (const auto& [key, run] : static_cast<const M&>(ctx).kernel.*Runs) {
      if (run.number == number) return Dyn{key};
    }
    return std::nullopt;
  }
  Text said([[maybe_unused]] Tasks& ctx, [[maybe_unused]] const Dyn& key) const override {
    if constexpr (std::is_null_pointer_v<decltype(Said)>) {
      stop("E-RUNTIME", "the key of a run that asks nobody");
    } else if constexpr (std::is_invocable_v<decltype(Said), M&, const Key&>) {
      return Said(of(ctx), key.as<Key>());
    } else {
      return Said(key.as<Key>());
    }
  }
  void sleep([[maybe_unused]] Tasks& ctx, [[maybe_unused]] const Dyn& key,
             [[maybe_unused]] const std::optional<Time>& until) const override {
    if constexpr (!std::is_null_pointer_v<decltype(Sleep)>) {
      Sleep(of(ctx), key.as<Key>(), until ? Option<Time>{*until} : Option<Time>{});
    }
  }

 private:
  static M& of(Tasks& ctx) {
    return static_cast<M&>(ctx);
  }
  // A function of the program, which has the machine as its first parameter where it reads one.
  template <auto F, class... Args>
  static auto asked(Tasks& ctx, const Args&... args) {
    if constexpr (std::is_invocable_v<decltype(F), M&, const Args&...>) {
      return F(of(ctx), args...);
    } else {
      return F(args...);
    }
  }
  static const Run* run(const Tasks& ctx, const Dyn& key) {
    const auto& runs = static_cast<const M&>(ctx).kernel.*Runs;
    const auto found = runs.find(key.as<Key>());
    return found == runs.end() ? nullptr : &found->second;
  }
};

// ---- steps ----

namespace detail {

// The variant of the journal's entries that a step is written as, by its number in the program.
template <class M, std::size_t Site>
using Made = std::variant_alternative_t<Site, decltype(M::Entry::alt)>;
// What it gives.
template <class M, std::size_t Site>
using Gave = typename decltype(Made<M, Site>::gave)::Value;

// What the journal has under this number, or what `make` gives, which is then there.
template <std::size_t Site, class M, class F>
Gave<M, Site> journalled(M& ctx, Int number, const F& make) {
  using Entry = typename M::Entry;
  const List<Int> path = ctx.here().at(number);
  const Task& task = ctx.here().task;
  const Dyn& key = ctx.here().key;
  if (const std::optional<Dyn> noted = task.noted(ctx, key, path)) {
    if (const auto* made = std::get_if<Site>(&noted->as<Entry>().alt)) return made->gave.get();
    stop("E-RUNTIME", "a journal that another program wrote");
  }
  auto gave = try_call([&]() -> Gave<M, Site> { return make(); });
  task.note(ctx, key, path, Dyn{Entry{Made<M, Site>{gave}}});
  return std::move(gave).get();
}

}  // namespace detail

// A step of a task, made once: what it gave is what the journal has after that.
template <std::size_t Site, class M, class F>
  requires std::invocable<const F&>
detail::Gave<M, Site> step(M& ctx, const F& make) {
  return detail::journalled<Site>(ctx, ctx.here().next(), [&]() -> detail::Gave<M, Site> {
    ctx.may_step();
    return make();
  });
}
// A call of a rule, by its number.
template <std::size_t Site, class M, class... Args>
detail::Gave<M, Site> step(M& ctx, int rule, const Args&... args) {
  using T = detail::Gave<M, Site>;
  return step<Site>(ctx, [&] { return ctx.template asked<T>([&] { return Event{rule, {Dyn{args}...}}; }); });
}

// A call of a task that has a run of its own, by its number: what that came to, or the pass ends here for as long as it
// has not ended. `start` is the start of that run.
template <std::size_t Site, class M, class F>
detail::Gave<M, Site> await(M& ctx, int called, const F& start) {
  using Entry = typename M::Entry;
  using Made = detail::Made<M, Site>;
  using Gave = decltype(Made::gave);
  // The last but one: behind the steps, before the time at which a block began.
  constexpr std::size_t waits = std::variant_size_v<decltype(Entry::alt)> - 2;
  const List<Int> path = ctx.here().at(ctx.here().next());
  const Task& task = ctx.here().task;
  const Dyn& key = ctx.here().key;
  std::optional<Dyn> noted = task.noted(ctx, key, path);
  if (!noted) {
    ctx.may_step();
    const auto entry = [&]() -> Entry {
      const auto did = try_call(start);
      if (!did.ok()) return Entry{Made{Gave::refused(did.failure())}};
      const auto& alt = did.value().alt;
      if (const auto* known = std::get_if<2>(&alt)) return Entry{Made{Gave::of(known->reply)}};
      const auto* began = std::get_if<0>(&alt);
      const Dyn of{began != nullptr ? began->key : std::get<1>(alt).key};
      return ctx.task(called)->waits(ctx, Int::of_size(Site), of).template as<Entry>();
    };
    noted = Dyn{entry()};
    task.note(ctx, key, path, *noted);
  }
  const auto& alt = noted->as<Entry>().alt;
  if (const auto* made = std::get_if<Site>(&alt)) return made->gave.get();
  if (const auto* waiting = std::get_if<waits>(&alt)) throw PassEnd{PassEnd::How::held, {Dyn{waiting->on}}, {}};
  stop("E-RUNTIME", "a journal that another program wrote");
}

// A step that asks the outside. In an app the pass ends where it stands, and the call goes out when the turn is written; the
// pass after its reply takes that for what the step gave. `make` is how a check makes it, on the spot; `fails` is what it
// says of a call that was lost.
template <std::size_t Site, class M, class Args, class F>
detail::Gave<M, Site> ask(M& ctx, const char* name, const char* fails, const Args& args, const F& make) {
  using T = detail::Gave<M, Site>;
  if (!ctx.between.is_app) return step<Site>(ctx, make);
  const Int number = ctx.here().next();
  return detail::journalled<Site>(ctx, number, [&]() -> T {
    const std::optional<Dyn> value = ctx.outside.reply(ctx.here().at(number), name, args, [&] { ctx.may_step(); });
    if (value) return value->template as<T>();
    if (fails == nullptr) stop("E-CLAIM", "the outside gave no value, and the program has no error for that");
    throw Failure{fails};
  });
}

// A read of the world by the task itself, the same in every pass over it. The access of a task is asked before a call by
// a test has a run.
template <std::size_t Site, class M, class F>
detail::Gave<M, Site> look(M& ctx, const F& read) {
  if (!ctx.passing()) return read();
  Strand& here = ctx.here();
  here.looks = here.looks + 1_i;
  return detail::journalled<Site>(ctx, -here.looks, read);
}

// ---- blocks ----

// One look at every branch of a block, or one new step of one of them.
class Round {
 public:
  Round(Tasks& ctx, Int block, std::optional<std::size_t> only) : ctx_(ctx), block_(block), only_(only) {}

  // The next branch, as far as it gets: its value when it ended well.
  template <class F>
  std::optional<std::invoke_result_t<F>> branch(const F& body) {
    std::optional<std::invoke_result_t<F>> value;
    look_into([&] { value.emplace(body()); });
    return value;
  }

  // The branches that want a new step.
  std::vector<std::size_t> live = {};
  // What those wait for that can only wait for a run, and until when at most; nothing when there is none.
  std::optional<PassEnd> held = {};
  // Whether a branch waits for a call that was out before this pass, and whether one does for a new one.
  bool away = false;
  bool asked = false;
  // Why the first of those that failed did; and whether one failed behind a branch that waits for a call, whose failure
  // would come first.
  std::optional<Failure> failed = {};
  bool is_behind = false;

  bool waits() const {
    return away || asked;
  }

 private:
  void look_into(Thunk<void> body);
  // More to wait for.
  void join(const PassEnd& more);

  Tasks& ctx_;
  Int block_;
  std::optional<std::size_t> only_;
  std::size_t next_ = 0;
};

namespace detail {

// When a block began: the last variant of an entry.
template <class M>
Time began(M& ctx, Int number) {
  using Entry = typename M::Entry;
  constexpr std::size_t last = std::variant_size_v<decltype(Entry::alt)> - 1;
  const Strand& here = ctx.here();
  List<Int> path = here.at(number);
  path.push_back(-1);
  if (const std::optional<Dyn> noted = here.task.noted(ctx, here.key, path)) {
    return std::get<last>(noted->as<Entry>().alt).at;
  }
  const Time now = ctx.now();
  here.task.note(ctx, here.key, path, Dyn{Entry{std::variant_alternative_t<last, decltype(Entry::alt)>{now}}});
  return now;
}

// Every branch as far as it gets, then one new step of one that wants it, until `decide` says what the block gives. One
// that gathers goes on only when none of its branches waits for a call that was out before: then what it does follows from
// the replies, and never from which came first.
template <std::size_t Site, bool Gathers, class M, class F>
Gave<M, Site> block(M& ctx, const F& decide) {
  const Int number = ctx.here().next();
  return journalled<Site>(ctx, number, [&]() -> Gave<M, Site> {
    const Time since = began(ctx, number);
    const Outside::Awaited before = ctx.outside.awaited;
    while (true) {
      Round all{ctx, number, std::nullopt};
      if (auto end = decide(all, since)) {
        // Nobody waits any more for what its branches wait for.
        ctx.outside.awaited = before;
        return std::move(*end).get();
      }
      if (all.live.empty() && !all.waits()) throw *std::move(all.held);
      if (all.live.empty() || (Gathers && (all.away || all.is_behind))) {
        throw PassEnd{all.away ? PassEnd::How::away : PassEnd::How::asked};
      }
      ctx.may_step();
      Round one{ctx, number, all.live.at(ctx.pick(all.live.size()))};
      decide(one, since);
    }
  });
}

}  // namespace detail

// `all`: every branch, a step of one of them at a time. Their values once each has one; the failure of the first that
// failed is the block's.
template <std::size_t Site, class M, class... Fs>
detail::Gave<M, Site> all(M& ctx, const Fs&... branches) {
  using T = detail::Gave<M, Site>;
  return detail::block<Site, true>(ctx, [&](Round& round, Time) -> std::optional<Outcome<T>> {
    // A braced list is evaluated in order.
    std::tuple<std::optional<std::invoke_result_t<Fs>>...> values{round.branch(branches)...};
    if (round.failed) return Outcome<T>::refused(*std::move(round.failed));
    return std::apply([](auto&... each) -> std::optional<Outcome<T>> {
      if (!(each.has_value() && ...)) return std::nullopt;
      return Outcome<T>::of(T{*std::move(each)...});
    }, values);
  });
}

// `race`: the value of the first branch that ends well; when all fail the failure of the first, and `Timeout` when that
// comes sooner.
template <std::size_t Site, class M, class... Fs>
detail::Gave<M, Site> race(M& ctx, std::optional<Time> timeout, const Fs&... branches) {
  using T = detail::Gave<M, Site>;
  return detail::block<Site, false>(ctx, [&](Round& round, Time since) -> std::optional<Outcome<T>> {
    std::optional<T> won;
    const auto run = [&](const auto& branch) {
      std::optional<T> value = round.branch(branch);
      if (!won) won = std::move(value);
    };
    (run(branches), ...);
    if (won) return Outcome<T>::of(*std::move(won));
    if (round.live.empty() && !round.held && !round.waits() && round.failed) {
      return Outcome<T>::refused(*std::move(round.failed));
    }
    if (!timeout) return std::nullopt;
    const Time until = since + *timeout;
    if (ctx.now() >= until) return Outcome<T>::refused(Failure{"Timeout"});
    const auto sooner = [&](std::optional<Time>& first) {
      first = std::min(first.value_or(until), until);
    };
    if (round.held) sooner(round.held->until);
    sooner(ctx.outside.awaited.until);
    return std::nullopt;
  });
}

}  // namespace rt

#endif  // RT_TASK_HPP
