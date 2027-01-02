// The `cli` library's runtime for C++ (libs/cli/real/cpp): an app in which something waits.
#include "lib/cli/waits/main.hpp"

#include <signal.h>
#include <unistd.h>

#include <algorithm>
#include <chrono>
#include <string_view>
#include <variant>

#include "lib/cli/args.hpp"
#include "lib/cli/log.hpp"
#include "lib/cli/out.hpp"
#include "lib/cli/waits/sender.hpp"
#include "lib/cli/waits/signals.hpp"

namespace lib::cli::waits {

namespace {

using std::chrono::milliseconds;
using std::chrono::steady_clock;

// The longest it sleeps before it looks at the clock and the file again.
constexpr milliseconds kLongest{1'000};

// A command that somebody typed: its lines, which are the answer to it, and the failure that refused it.
class Typed final : public Request {
 public:
  explicit Typed(const Call& call) : call_(call) {}

  bool is_done() const override {
    return is_done_;
  }
  void make(Held& held) override {
    try {
      static_cast<void>(held.call(*call_.command->rule, call_.values));
    } catch (const rt::Failure& failure) {
      refused_ = failure;
    }
    answer_ = take_lines(held.machine);
    is_done_ = true;
  }
  bool stopped(const std::string&) override {
    return false;
  }

  bool reads() const {
    return !call_.command->rule->writes;
  }
  const std::vector<std::string>& answer() const {
    return answer_;
  }
  Output output(const rt::meta::App& app) const {
    return refused_ ? refused(app, *refused_) : Output{};
  }

 private:
  const Call& call_;
  bool is_done_ = false;
  std::vector<std::string> answer_;
  std::optional<rt::Failure> refused_;
};

// Whether a turn has something to do: something is due, a reply is there, or a call that nobody makes any more.
bool is_due(const App& app, Turns& turns, const Left& left) {
  return (left.next && *left.next <= app.clock.now()) || turns.calls().is_ready();
}

// Turns until the call has its answer, nothing is ready and none of its calls to the outside is out.
Output call(const App& app, const Call& call) {
  Typed typed{call};
  const Bell bell;
  Sender sender{app, bell};
  Turns& turns = sender.turns();
  if (typed.reads()) {
    if (turns.look(typed)) {
      say(typed.answer());
      return typed.output(app.manifest);
    }
  }
  Late late;
  for (bool more = true; more || turns.calls().is_out();) {
    const bool is_asked = !typed.is_done();
    const Left left = sender.turn(is_asked ? std::vector<Request*>{&typed} : std::vector<Request*>{});
    late.say(left);
    if (is_asked && typed.is_done()) say(typed.answer());
    turns.calls().go_out();
    sender.send(left.lines);
    more = left.more || !typed.is_done();
    while (!more && turns.calls().is_out() && !is_due(app, turns, left)) {
      bell.wait(until(app.clock.now(), left.next));
    }
  }
  return typed.output(app.manifest);
}

// Turns whenever something is due, a reply came or another process wrote, until a signal ends it between two of them.
Output serve(const App& app, const std::vector<std::string_view>& args) {
  if (!args.empty()) return failure("unexpected argument \"" + std::string{args.front()} + "\"", kUsage);
  const Bell bell;
  // Listens first: whoever sees that it has its place may ask it to stop.
  const Signals signals{bell};
  Sender sender{app, bell};
  sender.stay([&] { return signals.came(); });
  Turns& turns = sender.turns();
  Late late;
  // Told to end, it waits so long for the calls that are out.
  std::optional<steady_clock::time_point> end;
  const auto left_of = [&] {
    return std::max(milliseconds{0}, std::chrono::ceil<milliseconds>(*end - steady_clock::now()));
  };
  const auto is_over = [&] {
    return end && (!turns.calls().is_out() || left_of().count() == 0);
  };
  while (true) {
    if (signals.came() && !end) {
      turns.calls().close();
      end = steady_clock::now() + kLast;
    }
    if (is_over()) {
      sender.finish();
      return {};
    }
    Left left;
    try {
      left = sender.turn({});
    } catch (const Unstored& unstored) {
      if (unstored.error == StoreError::Unwritable) {
        bell.wait(kPause);
      } else if (unstored.error != StoreError::Contended) {
        throw;
      }
      continue;
    }
    late.say(left);
    turns.calls().go_out();
    if (!sender.send(left.lines).empty()) {
      bell.wait(kPause);
      continue;
    }
    const auto is_told = [&] {
      return is_over() || (signals.came() && !end);
    };
    while (!left.more && !is_told() && !turns.changed() && !is_due(app, turns, left)) {
      bell.wait(std::min(until(app.clock.now(), left.next), end ? left_of() : kLongest));
    }
  }
}

Output run(const App& app, const std::vector<Own>& own, const std::vector<std::string_view>& args) {
  const auto all = commands(app.manifest);
  const Parsed parsed = parse(all, args);
  if (const auto* help = std::get_if<Help>(&parsed)) {
    std::vector<std::string> usages;
    for (const Own& one : own) usages.push_back(one.usage);
    const std::string text = help_text(app.manifest.executable, all, usages);
    return help->to_stdout ? Output{text, {}, 0} : Output{{}, text, kUsage};
  }
  // Without an argument there was help.
  const auto other = std::ranges::find(own, args.front(), &Own::name);
  const auto* usage = std::get_if<Usage>(&parsed);
  if (other == own.end() && usage != nullptr) return failure(usage->message, kUsage);
  write_all(STDERR_FILENO, unlogged(app.manifest));
  if (other != own.end()) return other->run(app, {args.begin() + 1, args.end()});
  return call(app, std::get<Call>(parsed));
}

}  // namespace

void Late::say(const Left& left) {
  fell_ += left.fell;
  if (left.more && !is_behind_ && left.since && left.fell > 0) {
    is_behind_ = true;
    write_all(STDERR_FILENO, "catching up: due since " + moment(*left.since) + "\n");
  }
  if (left.more) return;
  if (is_behind_) write_all(STDERR_FILENO, "caught up: " + std::to_string(fell_) + " done\n");
  *this = Late{};
}

std::chrono::milliseconds until(rt::Time now, const std::optional<rt::Time>& next) {
  if (!next) return kLongest;
  const auto ms = ((*next - now).n.value() + 999'999) / 1'000'000;
  return std::chrono::milliseconds{static_cast<int>(std::clamp<rt::int128>(ms, 0, kLongest.count()))};
}

int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv) {
  const Own stays{.name = "serve",
                  .usage = "serve  stays, and does what falls due at its time; without it the next command does",
                  .run = serve};
  return main_of(manifest, waits, waits.falls ? std::vector{stays} : std::vector<Own>{}, argc, argv);
}

int main_of(const rt::meta::App& manifest, const rt::meta::Waits& waits, const std::vector<Own>& own, int argc,
            char** argv) {
  // A reader of our output that has gone away is said: lines are kept that were not sent.
  ::signal(SIGPIPE, SIG_IGN);
  auto path = store_file(manifest);
  if (const std::string other = variable(manifest, "STORE"); path && !other.empty()) path = other;
  const App app{manifest, waits, std::move(path), Clock{variable(manifest, "CLOCK")}};
  try {
    return finish(run(app, own, {argv + std::min(argc, 1), argv + argc}));
  } catch (const Ended& ended) {
    return finish(ended.output);
  } catch (const Unstored& unstored) {
    return finish(store_failure(unstored.error, *app.path));
  } catch (const rt::Stop& stopped) {
    return finish(failure(stopped.code + ": " + stopped.message, kRefused));
  } catch (const rt::Blocked& blocked) {
    return finish(failure(blocked.code + ": " + blocked.message, kRefused));
  } catch (const std::exception& raised) {
    return finish(failure(bug_of(raised), kRefused));
  }
}

}  // namespace lib::cli::waits
