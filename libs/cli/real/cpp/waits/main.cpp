// The `cli` library's runtime for C++ (libs/cli/real/cpp): an app in which something waits.
#include "lib/cli/waits/main.hpp"

#include <signal.h>
#include <unistd.h>

#include <algorithm>
#include <chrono>
#include <string_view>
#include <variant>

#include "lib/cli/args.hpp"
#include "lib/cli/out.hpp"
#include "lib/cli/waits/sender.hpp"
#include "lib/cli/waits/signals.hpp"

namespace lib::cli::waits {

namespace {

// The longest it sleeps before it looks at the clock and the file again.
constexpr std::chrono::milliseconds kLongest{1'000};

// A command that somebody typed: its lines, which are the answer to it, and the name of its refusal.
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
      refused_ = failure.name;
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
  Output output() const {
    return refused_ ? failure(*refused_, kRefused) : Output{};
  }

 private:
  const Call& call_;
  bool is_done_ = false;
  std::vector<std::string> answer_;
  std::optional<std::string> refused_;
};

// Turns until the call has its answer and nothing is ready.
Output call(const App& app, const Call& call) {
  Typed typed{call};
  Sender sender{app};
  if (typed.reads()) {
    sender.turns().look(typed);
    if (typed.is_done()) {
      say(typed.answer());
      return typed.output();
    }
  }
  Late late;
  for (bool more = true; more || !typed.is_done();) {
    const bool is_asked = !typed.is_done();
    const Left left = sender.turn(is_asked ? std::vector<Request*>{&typed} : std::vector<Request*>{});
    late.say(left);
    if (is_asked && typed.is_done()) say(typed.answer());
    sender.send(left.lines);
    more = left.more;
  }
  return typed.output();
}

// Turns whenever something is due or another process wrote, until a signal ends it between two of them.
Output serve(const App& app, const std::vector<std::string_view>& args) {
  if (!args.empty()) return failure("unexpected argument \"" + std::string{args.front()} + "\"", kUsage);
  Sender sender{app};
  sender.stay();
  const Signals signals;
  Late late;
  while (!signals.came()) {
    Left left;
    try {
      left = sender.turn({});
    } catch (const Unstored& unstored) {
      if (unstored.error == StoreError::Contended) continue;
      throw;
    }
    late.say(left);
    sender.send(left.lines);
    while (!left.more && !signals.came() && !sender.turns().changed()) {
      const auto wait = until(app.clock.now(), left.next);
      if (wait.count() <= 0) break;
      signals.sleep(wait);
    }
  }
  return {};
}

Output run(const App& app, const std::vector<Own>& own, const std::vector<std::string_view>& args) {
  const auto all = commands(app.manifest);
  const Parsed parsed = parse(all, args);
  if (const auto* help = std::get_if<Help>(&parsed)) {
    std::vector<std::string> usages;
    for (const Own& one : own) usages.push_back(one.usage);
    const std::string text = help_text(bin_of(app.manifest), all, usages);
    return help->to_stdout ? Output{text, {}, 0} : Output{{}, text, kUsage};
  }
  // Without an argument there was help.
  const auto other = std::ranges::find(own, args.front(), &Own::name);
  if (other != own.end()) return other->run(app, {args.begin() + 1, args.end()});
  if (const auto* usage = std::get_if<Usage>(&parsed)) return failure(usage->message, kUsage);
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
  const Own stays{.name = "serve", .usage = "serve", .run = serve};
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
  }
}

}  // namespace lib::cli::waits
