// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What happens between the commits of a program in which something waits: calls from outside every rule, what waits for
// their end, the clock, and what a test makes go wrong. The states, and most of what changes them, are the program's
// own, in its module `kernel`; here is what no function of it says: what is one commit, and what comes next.
#ifndef RT_WORLD_HPP
#define RT_WORLD_HPP

#include <cstddef>
#include <cstdint>
#include <optional>
#include <set>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include "rt/atomic.hpp"
#include "rt/random.hpp"
#include "rt/thunk.hpp"
#include "rt/time.hpp"
#include "rt/value.hpp"

namespace rt {

// The numbers of the world that no rule of the program writes.
struct Counters {
  Int commits;
  Int starts;
  Int ids;
  Int seed;
  Int words;
};

// Something that falls due: a timer, by the number of its rule; the deadline of a flow; the end of a run's sleep.
struct Due {
  enum class Kind { timer, deadline, wake };
  Time at;
  Kind kind;
  int rule;
  // What the program calls it.
  Dyn what;
};

// The deliveries of one commit to one listener keep their order; lanes overtake each other.
struct Lane {
  Int commit;
  int listener;
  friend bool operator==(const Lane&, const Lane&) = default;
};

// Which half of a call to the outside is lost.
enum class Leg { reply, request };
Text show(Leg leg);

// How a call to the outside ends.
enum class CallEnd { replies, loses_reply, loses_request, twice, crashes };

// How many of the next calls each fault hits.
struct Faults {
  std::uint32_t conflicts = 0;
  std::uint32_t requests = 0;
  std::uint32_t replies = 0;
  std::uint32_t twice = 0;

  // What the next call that can be lost meets, which is that much less to come.
  std::optional<CallEnd> next();
  bool operator==(const Faults&) const = default;
};

// How a pass over a run of a task ends before its body does (rt/task.hpp). It is no failure, so no `else` sees it, and no check reports it.
struct PassEnd {
  // `held`: it waits for a run. `away` and `asked`: for a call to the outside, one that was out before it, or its own.
  enum class How { paused, held, away, asked, enough, overrun };
  How how;
  // Of a pass that is held: the runs that it waits for, and until when at most.
  std::vector<Dyn> on = {};
  std::optional<Time> until = {};
};

// Who keeps the steps of a trace.
class Watcher {
 public:
  virtual ~Watcher() = default;
  virtual void happened(const Event& event, const Reply& reply, Time at) = 0;
  // Whether every state that a program sees is as the last step left it.
  virtual bool unmoved() const = 0;
};

// Which calls to the outside go wrong in a trace of which that is written down, counted from its first.
struct Plan {
  std::size_t from = 0;
  // And every one after it.
  bool on = false;
  CallEnd how = CallEnd::replies;
};
struct Planned {
  Plan plan;
  // Of each call so far, whether it can be lost.
  std::vector<bool> made = {};
};

// What a trace adds to a run.
struct Traced {
  // Nobody watches the calls that lead to where a trace starts.
  Watcher* watcher = nullptr;
  // The timers that fire, by the numbers of their rules.
  std::vector<int> fires = {};
  // A call to the outside may be lost, and a crash may cut it off.
  bool lossy = false;
  bool crashes = false;
  // Deliveries that may come once more.
  std::vector<Dyn> again = {};
  std::optional<Planned> planned = {};
};

// What a run of a check knows beside its world.
struct Between {
  Faults faults = {};
  // Where an order is drawn from; without it nothing overtakes.
  std::optional<Rng> order = {};
  std::optional<Traced> traced = {};
  // The seed of the checks: every run of one has its own from it.
  std::uint64_t base = 0;
  // A test set the seed that words are drawn from.
  bool seeded = false;
  // The world is the end of another test's, and so is its seed.
  bool goes_on = false;
  // It is no check but an app: chance is the system's.
  bool is_app = false;
};

// What follows one call: each turn, and what falls due while the call waits.
class Follows {
 public:
  // One turn more, or an answer to a call that nothing ever ends. Whether it is one of the last.
  bool turn();
  void goes_on(std::string who) {
    going_.insert(std::move(who));
  }

 private:
  int turns_ = 0;
  // Whose turn among the last left as much under way as there was.
  std::set<std::string> going_;
};

// The machine of a program in which something waits.
class Waiting : public Atomic {
 public:
  Waiting() = default;
  virtual ~Waiting() = default;

  Between between;

  // ---- calls from outside every rule ----

  // One commit, or nothing at all.
  template <class F>
  std::invoke_result_t<F> commit(const F& call) {
    return through(&Waiting::commit_one, call);
  }
  // A call by a test: a commit, and then everything that it causes.
  template <class F>
  std::invoke_result_t<F> call(const F& rule) {
    return through(&Waiting::call_one, rule);
  }
  // A call that is a step of a trace, by its rule's number. Defaults that stand for arguments are evaluated in its commit.
  Reply called(Thunk<Event> event);
  // The same by a task: the rule's value, or its refusal.
  template <class T>
  T asked(Thunk<Event> event) {
    const Reply reply = called(event);
    if (!reply.ok()) throw reply.failure();
    return reply.value().as<T>();
  }
  // What a trace calls.
  virtual void begin(const Event& event) {
    called([&] { return event; });
  }
  // A call to the outside: its request or its reply may be lost, and it may arrive twice. `fails` is what it says then.
  template <class F>
  std::invoke_result_t<F> send(const char* fails, const F& call) {
    using T = std::invoke_result_t<F>;
    if constexpr (std::is_void_v<T>) {
      send_one(fails, call, call);
    } else {
      std::optional<T> reply;
      send_one(fails, [&] { reply.emplace(call()); }, [&] { static_cast<void>(call()); });
      return *std::move(reply);
    }
  }

  // Runs what waits, and what that causes, until nothing does.
  void settle();
  // The same, as more of what follows a call.
  void settle(Follows& call);
  // One of `n`: the first, unless an order is drawn.
  std::size_t pick(std::size_t n) {
    return n > 1 && between.order ? between.order->below(n) : 0;
  }

  // ---- time ----

  // `clock.at(t)`: it is `t`, and nothing happened on the way.
  void at(Time t);
  // `clock.advance(d)`: everything that falls due until then happens at its time.
  void advance(Time d);
  // `tasks.drain()`: time passes until no run sleeps.
  void drain();
  // What falls due and may: a trace has only some of the timers.
  std::vector<Due> what_is_due();
  // Does the first thing that is due. Of several at one time a test does the first in the source: it has one story. A
  // trace has all of them.
  virtual void do_first(const std::vector<Due>& due);
  // One of them happens, whatever else is due.
  void comes_due(const Due& what);

  // ---- what only a test says ----

  // `store.conflict(n)`, `net.duplicate(n)`, `net.drop(n, leg)`.
  void conflict(Int n);
  void duplicate(Int n);
  void drop(Int n, Leg leg);
  // `random.seed(n)`.
  void seed(Int n);
  // The numbers of this world are those of `seed`, unless another test handed its own on.
  void seed_world(std::uint64_t seed);

  // ---- what the program says of itself, in waits.cpp ----

  virtual Counters counters() const = 0;
  // A write like one of a rule: a step that is taken back takes it back.
  virtual void set_counters(const Counters& counters) = 0;
  virtual Time now() const = 0;
  virtual void set_now(Time now) = 0;
  // Sets the time: each timer is due next at its first time after it.
  virtual void set_time(Time to) = 0;
  // Calls the rule of an event.
  virtual Dyn run(const Event& event) = 0;
  // The rule that this one stands for: it calls that for its first argument, and a trace has only that call.
  virtual std::optional<int> on_behalf(int /*rule*/) const {
    return std::nullopt;
  }
  // What may run now, in order.
  virtual std::vector<Dyn> ready() = 0;
  // Whose turn it is, by the whole name of the rule.
  virtual Text who(const Dyn& turn) = 0;
  // How much is under way: deliveries that wait, and runs that have not ended.
  virtual Int unfinished() = 0;
  virtual void perform(const Dyn& turn) = 0;
  // The same for an app: without a run that waits for the outside.
  virtual std::vector<Dyn> runnable() {
    return ready();
  }
  // Calls whom an item of the queue waits for.
  virtual void deliver(const Dyn& queued) = 0;
  // That of a delivery; a call that a run left behind has none.
  virtual std::optional<Lane> lane(const Dyn& queued) const = 0;
  // What falls due, the first first.
  virtual std::vector<Due> due() = 0;
  virtual void fall(const Dyn& what) = 0;
  // Whatever is still under way is gone.
  virtual void forget() = 0;

 protected:
  // Called when a commit has ended well.
  void committed();
  // Something was a step of a trace.
  void happened(const Event& event, const Reply& reply);
  // An item has left the queue: it is delivered. In a trace it may come once more, and the one of its lane before it no
  // longer.
  void take(const Dyn& queued);
  // The rule of a timer. It is no step of a trace when it changed nothing, refused nothing and made nothing run.
  void fire(Thunk<Event> event);
  // The rule of a deadline has moved its place.
  void passed(const Event& event);

  void commit_one(Thunk<void> call);

 private:
  // What `call` gives, evaluated by one of the two below; it may be evaluated again, and the last time counts.
  template <class F>
  std::invoke_result_t<F> through(void (Waiting::*by)(Thunk<void>), const F& call) {
    using T = std::invoke_result_t<F>;
    if constexpr (std::is_void_v<T>) {
      (this->*by)(call);
    } else {
      std::optional<T> value;
      (this->*by)([&] { value.emplace(call()); });
      return *std::move(value);
    }
  }
  void call_one(Thunk<void> call);
  void send_one(const char* fails, Thunk<void> call, Thunk<void> again);
  CallEnd answer(bool can_fail);
  // One commit of an event, which is left in `made` once its arguments are there.
  Reply commit_event(Thunk<Event> event, std::optional<Event>& made);
};

// Calls a rule with the arguments of an event.
template <class T, class M, class... Ps>
Dyn run(T (*rule)(M&, Ps...), M& ctx, const std::vector<Dyn>& args) {
  return [&]<std::size_t... I>(std::index_sequence<I...>) {
    if constexpr (std::is_void_v<T>) {
      rule(ctx, args.at(I).template as<std::decay_t<Ps>>()...);
      return Dyn{unit};
    } else {
      return Dyn{rule(ctx, args.at(I).template as<std::decay_t<Ps>>()...)};
    }
  }(std::index_sequence_for<Ps...>{});
}

}  // namespace rt

#endif  // RT_WORLD_HPP
