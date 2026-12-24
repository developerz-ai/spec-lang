// The `cli` library's runtime for C++ (libs/cli/real/cpp): a turn of an app in which something waits. One hold of the
// store's lock, some commits, one write; killed before the write, nothing of it happened.
#ifndef LIB_CLI_WAITS_TURN_HPP
#define LIB_CLI_WAITS_TURN_HPP

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "lib/cli/args.hpp"
#include "lib/cli/shell.hpp"
#include "lib/cli/waits/clock.hpp"
#include "program/machine.hpp"

namespace lib::cli::waits {

// The run is over, and this is what the shell is told.
struct Ended {
  Output output;
};
// Others were at the store for the whole of the patience.
struct Contended {};

// What a turn needs of an app.
struct App {
  const rt::meta::App& manifest;
  const rt::meta::Waits& waits;
  // Where the store is; without one the world lives as long as the process.
  std::optional<std::string> path;
  Clock clock;
};

// What a call came to: its lines, which are the answer to it, and the name of its refusal.
struct Reply {
  std::vector<std::string> answer;
  std::optional<std::string> refused;
};

// A call that the user makes; its reply is there when a turn got to it.
struct Request {
  const Call& call;
  std::optional<Reply> reply = {};
};

// What a turn leaves.
struct Left {
  // Something is ready or due that this turn had no room for.
  bool more = false;
  // When the next thing falls due.
  std::optional<rt::Time> next = {};
  // The lines that nobody has sent yet, the first first.
  std::vector<std::string> lines = {};
  // How many things fell due in it, and when the first of them was.
  std::size_t fell = 0;
  std::optional<rt::Time> since = {};
};

// The world of a turn, and what a store holds beside its states.
struct Held {
  Held();

  program::Machine machine;
  // What waits has said and nobody has sent yet.
  std::vector<std::string> lines;
  // There was no store: the world begins.
  bool begins = true;
};

class Turns {
 public:
  // Runs before the lock is let go, and is told what is left.
  using Last = std::function<void(const Left&)>;

  explicit Turns(const App& app) : app_(app) {}

  // Does what is due, then the call when there is one, then what is ready.
  Left take(Request* request, const Last& last);
  // Takes out so many lines, for they were sent, and does nothing else.
  Left sent(std::size_t count, const Last& last);
  // A call of a rule that only reads. Without a reply something is due, ready or not sent, which goes first.
  void look(Request& request);
  // Whether another process wrote the store since the last turn.
  bool changed() const;

 private:
  void hold(bool writes, const std::function<void(Held&)>& body, const std::function<void()>& last);
  Left perform(Held& held, Request* request) const;
  // Does what is ready and what is due while there is room; how many things fell due.
  std::size_t go_on(Held& held, rt::Time now, std::size_t& room) const;
  void answer(Held& held, Request& request) const;
  Left left(Held& held, rt::Time now) const;
  // The time of a turn: the clock's, and never less than the world has seen.
  rt::Time now(Held& held) const;
  rt::Time time_of(Held& held) const;
  // What moves the world on; null where the program only keeps replies.
  rt::Waiting* live(Held& held) const;

  const App& app_;
  // The world of an app without a store.
  std::optional<Held> own_;
  // What the file was when the last turn let go of it.
  std::optional<Mark> mark_;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_TURN_HPP
