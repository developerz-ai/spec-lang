// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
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
    if (end.how == PassEnd::How::held) {
      join(end);
    } else if (end.how == PassEnd::How::paused) {
      live.push_back(n);
    } else {
      throw;
    }
  }
}

void Round::join(const PassEnd& more) {
  if (!held) {
    held = more;
    return;
  }
  held->on.insert(held->on.end(), more.on.begin(), more.on.end());
  if (more.until) held->until = std::min(held->until.value_or(*more.until), *more.until);
}

// ---- runs ----

std::optional<Tasks::Ended> Tasks::pass(const Task& task, const Dyn& key, Strand::Left left) {
  std::optional<Task::Args> args = task.args(*this, key);
  if (!args) return std::nullopt;
  if (!task.since(*this, key)) task.begin(*this, key);
  std::optional<PassEnd> held;
  const auto reply = [&]() -> std::optional<Reply> {
    Strand strand{task, key, left};
    const Entered entered{*this, strand};
    try {
      return reply_of([&] { return task.body(*this, *args); });
    } catch (const PassEnd& end) {
      if (end.how == PassEnd::How::held) held = end;
      if (end.how == PassEnd::How::held || end.how == PassEnd::How::paused) return std::nullopt;
      return end.how == PassEnd::How::overrun ? Reply{Failure{"Overrun"}} : Reply{Dyn{unit}};
    }
  }();
  if (held && task.hold(*this, key, *held)) {
    throw Blocked{"F-BLOCKED", "a run waits for one that waits for it, and nothing is left to end either"};
  }
  return reply ? std::optional{Ended{*std::move(args), *reply}} : std::nullopt;
}

bool Tasks::over(const Task& task, const Dyn& key, const Reply& reply, bool direct) {
  if (reply.ok()) {
    task.well(*this, key, reply.value());
  } else {
    static constexpr std::string_view before = "fail ";
    const Failure& failure = reply.failure();
    if (!task.failed(*this, key, failure.name, show(failure).substr(before.size()), direct)) return false;
  }
  task.ended(*this, key, reply);
  if (awaited_ && awaited_->is(task, key)) awaited_->end = reply;
  return true;
}

void Tasks::go_on(int number, const Dyn& key) {
  const Task& of = *task(number);
  const std::optional<Ended> ended = pass(of, key, between.traced ? Strand::Left::one : Strand::Left::any);
  if (!ended) return;
  // The attempt that a test called, and that had to wait: nobody but the test hears of its end.
  if (awaited_ && awaited_->direct && awaited_->is(of, key)) {
    over(of, key, ended->reply, true);
    return;
  }
  if (!over(of, key, ended->reply, false)) return;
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
  const bool began = did.kind == Started::Kind::began;
  if (began) {
    if (const std::optional<Ended> ended = pass(task, did.of, Strand::Left::any)) {
      over(task, did.of, ended->reply, true);
      if (!ended->reply.ok()) throw ended->reply.failure();
      return ended->reply.value();
    }
  }
  return await_end({task, did.of, began});
}

Dyn Tasks::await_end(Awaited run) {
  awaited_.emplace(std::move(run));
  while (true) {
    settle();
    if (awaited_->end) break;
    const std::vector<Due> due = what_is_due();
    if (due.empty()) stop("E-RUNTIME", "a run that nothing ends");
    comes_due(due.front());
  }
  const Reply reply = *std::move(awaited_->end);
  awaited_.reset();
  if (!reply.ok()) throw reply.failure();
  return reply.value();
}

}  // namespace rt
