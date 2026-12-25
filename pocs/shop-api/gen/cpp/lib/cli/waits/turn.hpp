// The `cli` library's runtime for C++ (libs/cli/real/cpp): a turn of an app in which something waits. One hold of the
// store's lock, some commits, one write; killed before the write, nothing of it happened. The calls to the outside that it
// came to go out when it has let go.
#ifndef LIB_CLI_WAITS_TURN_HPP
#define LIB_CLI_WAITS_TURN_HPP

#include <chrono>
#include <exception>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "lib/cli/shell.hpp"
#include "lib/cli/waits/calls.hpp"
#include "lib/cli/waits/clock.hpp"
#include "program/machine.hpp"

namespace lib::cli::waits {

// The run is over, and this is what the shell is told.
struct Ended {
  Output output;
};
// The store did not take the turn, or others were at it for the whole of the patience: nothing of the turn happened.
struct Unstored {
  StoreError error;
};

// What a turn needs of an app.
struct App {
  const rt::meta::App& manifest;
  const rt::meta::Waits& waits;
  // Where the store is; without one the world lives as long as the process.
  std::optional<std::string> path;
  Clock clock;
};

struct Held;

// A call from outside, which waits for a turn.
class Request {
 public:
  virtual ~Request() = default;
  // A turn made it, and it has its reply.
  virtual bool is_done() const = 0;
  // Makes the call, or refuses it. What it throws ends the turn.
  virtual void make(Held& held) = 0;
  // Whether a stop with this code is a reply to it: then it is undone alone, and the turn goes on.
  virtual bool stopped(const std::string& code) = 0;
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
  explicit Held(const App& of);

  // What moves the world on; null where nothing waits.
  rt::Waiting* live();
  // Those of its calls to the outside; null where no task makes one.
  rt::Tasks* asking();
  rt::Time time();
  // A rule as one commit, or a `fn`.
  rt::Data call(const rt::meta::Callable& callable, const rt::meta::Args& values);

  const App& app;
  program::Machine machine;
  // What waits has said and nobody has sent yet.
  std::vector<std::string> lines;
  // There was no store: the world begins.
  bool begins = true;
};

// The code of a stop that is an exception of the runtime, which is said on standard error.
std::string stop_of(const std::exception& raised);

class Turns {
 public:
  // Runs before the lock is let go, and is told what is left.
  using Last = std::function<void(const Left&)>;

  // The bell rings at each reply from the outside, which the next turn takes. `patience`: how long a turn waits for others
  // that use the store.
  Turns(const App& app, const Bell& bell, std::chrono::milliseconds patience)
      : app_(app), patience_(patience), calls_(app.path, app.waits, bell) {}

  // Takes out so many lines that were said, then does what is due, then what the replies make ready, then each of the
  // requests with what it makes ready. A turn may have no room for the last of them. What it takes of the calls to the outside is made by `calls().go_out()`.
  Left take(const std::vector<Request*>& requests, std::size_t said, const Last& last);
  // From here on a turn waits so long for others that use the store.
  void wait_for(std::chrono::milliseconds patience) {
    patience_ = patience;
  }
  // Takes out so many lines, for they were sent, and does nothing else.
  Left sent(std::size_t count, const Last& last);
  // A call that only reads; whether it was made. It was not when something is due, ready or not sent, which goes first; or
  // when it has said a line that is not its answer, for that is kept by the write of a turn. Whoever `stays` sends in its
  // own time what is not sent, and answers meanwhile.
  bool look(Request& request, bool stays = false);
  // Whether another process wrote the store since the last turn.
  bool changed() const;

  Calls& calls() {
    return calls_;
  }

 private:
  // The world as the last turn left it, and what the store holds of it.
  struct Known {
    explicit Known(const App& app) : held(app) {}

    Held held;
    // The bytes of the store; none where there was none.
    std::optional<std::string> bytes = {};
    // The time in them, and what a turn can change beside it.
    rt::Time at = {};
    std::optional<std::string> beside = {};
  };

  void hold(bool writes, const std::function<void(Held&)>& body, const std::function<void()>& last);
  std::unique_ptr<Known> read(const std::string& path);
  // Whether what the turn did stands: what is in no store is not kept, for another process would not know of it.
  bool write(const std::string& path, Known& known);

  const App& app_;
  std::chrono::milliseconds patience_;
  // Of an app without a store the only one there is; else good as long as the file is the one it was.
  std::unique_ptr<Known> known_;
  // What the file was when the last turn let go of it.
  std::optional<Mark> mark_;
  Calls calls_;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_TURN_HPP
