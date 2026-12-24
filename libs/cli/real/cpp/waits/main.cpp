// The `cli` library's runtime for C++ (libs/cli/real/cpp): an app in which something waits.
#include "lib/cli/waits/main.hpp"

#include <signal.h>
#include <unistd.h>

#include <algorithm>
#include <chrono>
#include <string_view>

#include "lib/cli/waits/sender.hpp"
#include "lib/cli/waits/signals.hpp"

namespace lib::cli::waits {

namespace {

// The command that stays.
constexpr std::string_view kServe = "serve";

// The longest it sleeps before it looks at the clock and the file again.
constexpr std::chrono::milliseconds kLongest{1'000};

// Says on standard error that what was due did not fit into one turn, and when all of it was done.
class Late {
 public:
  void say(const Left& left) {
    fell_ += left.fell;
    if (left.more && !is_behind_ && left.since && left.fell > 0) {
      is_behind_ = true;
      write_all(STDERR_FILENO, "catching up: due since " + moment(*left.since) + "\n");
    }
    if (left.more) return;
    if (is_behind_) write_all(STDERR_FILENO, "caught up: " + std::to_string(fell_) + " done\n");
    *this = Late{};
  }

 private:
  std::size_t fell_ = 0;
  bool is_behind_ = false;
};

Output replied(const Reply& reply) {
  return reply.refused ? failure(*reply.refused, kRefused) : Output{};
}

// Turns until the call has its answer and nothing is ready.
Output call(const App& app, const Call& call) {
  Request request{call};
  Sender sender{app};
  if (!call.command->rule->writes) {
    sender.turns().look(request);
    if (request.reply) {
      say(request.reply->answer);
      return replied(*request.reply);
    }
  }
  Late late;
  bool is_answered = false;
  for (bool more = true; more || !request.reply;) {
    const Left left = sender.turn(&request);
    late.say(left);
    if (request.reply && !is_answered) {
      is_answered = true;
      say(request.reply->answer);
    }
    sender.send(left.lines);
    more = left.more;
  }
  return replied(*request.reply);
}

// How long until then, none of the milliseconds cut off, the longest at most.
std::chrono::milliseconds until(rt::Time now, const std::optional<rt::Time>& next) {
  if (!next) return kLongest;
  const auto ms = ((*next - now).n.value() + 999'999) / 1'000'000;
  return std::chrono::milliseconds{static_cast<int>(std::clamp<rt::int128>(ms, 0, kLongest.count()))};
}

// Turns whenever something is due or another process wrote, until a signal ends it between two of them.
Output serve(const App& app) {
  // Listens first: whoever sees that it has its place may ask it to stop.
  const Signals signals;
  Sender sender{app};
  sender.stay();
  Late late;
  while (!signals.came()) {
    Left left;
    try {
      left = sender.turn(nullptr);
    } catch (const Contended&) {
      continue;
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

Output run(const App& app, const std::vector<std::string_view>& args) {
  const std::string bin = bin_of(app.manifest);
  const auto all = commands(app.manifest);
  std::vector<std::string> own;
  if (app.waits.falls) own.emplace_back(kServe);
  const Parsed parsed = parse(all, args);
  if (const auto* help = std::get_if<Help>(&parsed)) {
    const std::string text = help_text(bin, all, own);
    return help->to_stdout ? Output{text, {}, 0} : Output{{}, text, kUsage};
  }
  if (app.waits.falls && args[0] == kServe) {
    if (args.size() == 1) return serve(app);
    return failure("unexpected argument \"" + std::string{args[1]} + "\"", kUsage);
  }
  if (const auto* usage = std::get_if<Usage>(&parsed)) return failure(usage->message, kUsage);
  return call(app, std::get<Call>(parsed));
}

}  // namespace

int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv) {
  // A reader of our output that has gone away is said: lines are kept that were not sent.
  ::signal(SIGPIPE, SIG_IGN);
  auto path = store_file(manifest);
  if (const std::string other = variable(manifest, "STORE"); path && !other.empty()) path = other;
  const App app{manifest, waits, std::move(path), Clock{variable(manifest, "CLOCK")}};
  try {
    return finish(run(app, {argv + std::min(argc, 1), argv + argc}));
  } catch (const Ended& ended) {
    return finish(ended.output);
  } catch (const Contended&) {
    return finish(failure("Contended", kRefused));
  } catch (const rt::Stop& stopped) {
    return finish(failure(stopped.code + ": " + stopped.message, kRefused));
  } catch (const rt::Blocked& blocked) {
    return finish(failure(blocked.code + ": " + blocked.message, kRefused));
  }
}

}  // namespace lib::cli::waits
