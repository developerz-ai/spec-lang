#include "rt/task.hpp"

#include <string_view>

namespace rt {

// A strand while a pass is in it.
class Tasks::Entered {
 public:
  Entered(Tasks& ctx, Strand& strand) : ctx_(ctx), outer_(std::exchange(ctx.strand_, &strand)) {}
  ~Entered() {
    ctx_.strand_ = outer_;
  }
  Entered(const Entered&) = delete;
  Entered& operator=(const Entered&) = delete;

 private:
  Tasks& ctx_;
  Strand* outer_;
};

// ---- of a pass ----

Strand& Tasks::here() {
  if (strand_ == nullptr) stop("E-RUNTIME", "a step of a task outside of a run");
  return *strand_;
}

void Tasks::may_step() {
  Strand& strand = here();
  if (strand.left == Strand::Left::none) throw PassEnd{PassEnd::How::paused};
  if (strand.left == Strand::Left::one) strand.left = Strand::Left::none;
  const std::optional<Within>& within = strand.task.within;
  if (!within || within->over == Within::Over::report) return;
  const std::optional<Time> since = strand.task.since(*this, strand.key);
  if (!since || now() - *since <= within->limit) return;
  throw PassEnd{within->over == Within::Over::stop ? PassEnd::How::enough : PassEnd::How::overrun};
}

void Tasks::inside(Int block, Int branch, Strand::Left& left, Thunk<void> body) {
  const Strand& outer = here();
  Strand inner{outer.task, outer.key, left, outer.at(block)};
  inner.path.push_back(branch);
  struct Kept {
    Strand::Left& to;
    const Strand& of;
    ~Kept() {
      to = of.left;
    }
  };
  const Kept kept{left, inner};
  const Entered entered{*this, inner};
  body();
}

void Tasks::inline_one(Thunk<void> body) {
  Strand& strand = here();
  inside(strand.next(), 0, strand.left, body);
}

void Round::look_into(Thunk<void> body) {
  const std::size_t n = next_++;
  if (only_ && *only_ != n) return;
  Strand::Left left = only_ ? Strand::Left::one : Strand::Left::none;
  try {
    ctx_.inside(block_, Int::of_size(n), left, body);
  } catch (const Failure& failure) {
    if (!failed) failed = failure;
  } catch (const PassEnd& end) {
    if (end.how != PassEnd::How::paused) throw;
    live.push_back(n);
  }
}

// ---- runs ----

std::optional<Tasks::Ended> Tasks::pass(const Task& task, const Dyn& key, Strand::Left left) {
  std::optional<Task::Args> args = task.args(*this, key);
  if (!args) return std::nullopt;
  if (!task.since(*this, key)) task.begin(*this, key);
  const auto reply = [&]() -> std::optional<Reply> {
    Strand strand{task, key, left};
    const Entered entered{*this, strand};
    try {
      return reply_of([&] { return task.body(*this, *args); });
    } catch (const PassEnd& end) {
      if (end.how == PassEnd::How::paused) return std::nullopt;
      return end.how == PassEnd::How::overrun ? Reply{Failure{"Overrun"}} : Reply{Dyn{unit}};
    }
  }();
  return reply ? std::optional{Ended{*std::move(args), *reply}} : std::nullopt;
}

bool Tasks::over(const Task& task, const Dyn& key, const Reply& reply, bool direct) {
  if (reply.ok()) {
    task.well(*this, key, reply.value());
    return true;
  }
  static constexpr std::string_view before = "fail ";
  return task.failed(*this, key, reply.failure().name, show(reply.failure()).substr(before.size()), direct);
}

void Tasks::go_on(int number, const Dyn& key) {
  const Task& of = *task(number);
  const std::optional<Ended> ended = pass(of, key, between.traced ? Strand::Left::one : Strand::Left::any);
  if (!ended || !over(of, key, ended->reply, false)) return;
  committed();
  happened(Event{number, ended->args}, ended->reply);
}

void Tasks::begin(const Event& event) {
  if (task(event.rule) == nullptr) return Waiting::begin(event);
  start(event.rule, [&] { return event; });
}

void Tasks::start(int number, Thunk<Event> event) {
  std::optional<Event> made;
  std::optional<Started> did;
  try {
    commit_one([&] {
      made.reset();
      made = event();
      did = task(number)->start(*this, made->args);
    });
  } catch (const Failure& refusal) {
    if (made) happened(*made, Reply{refusal});
    return;
  }
  if (did->kind == Started::Kind::known) happened(*made, Reply{did->of});
}

Dyn Tasks::direct(int number, const Task::Args& args) {
  const Reply reply = reply_of([&] { return attempt(*task(number), args); });
  settle();
  if (!reply.ok()) throw reply.failure();
  return reply.value();
}

Dyn Tasks::attempt(const Task& task, const Task::Args& args) {
  task.access(*this, args);
  const Started did = task.start(*this, args);
  if (did.kind == Started::Kind::known) return did.of;
  if (did.kind == Started::Kind::joined) {
    stop("E-UNSUPPORTED", "a call of a task whose run waits for its next attempt");
  }
  const std::optional<Ended> ended = pass(task, did.of, Strand::Left::any);
  if (!ended) stop("E-RUNTIME", "an attempt that did not end");
  over(task, did.of, ended->reply, true);
  if (!ended->reply.ok()) throw ended->reply.failure();
  return ended->reply.value();
}

}  // namespace rt
