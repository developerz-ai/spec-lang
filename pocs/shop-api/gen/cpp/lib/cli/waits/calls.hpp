// The `cli` library's runtime for C++ (libs/cli/real/cpp): the calls to the outside that this process makes, each on a thread
// of its own. They go out when the turn that wrote them has let go of the lock, and are answered in a later one.
// libs/cli/real/README.md says it for every language.
#ifndef LIB_CLI_WAITS_CALLS_HPP
#define LIB_CLI_WAITS_CALLS_HPP

#include <chrono>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "lib/cli/file.hpp"
#include "rt/meta.hpp"
#include "rt/task.hpp"

namespace lib::cli::waits {

// What a process waits for between two turns: whoever is told something rings, on any thread and in a handler of a signal.
class Bell {
 public:
  Bell();
  // Sleeps so long, or until it rings; each ring is heard once.
  void wait(std::chrono::milliseconds time) const;
  // The end that a byte is written to.
  [[nodiscard]] int end() const {
    return in_.get();
  }
  static void ring(int end);

 private:
  UniqueFd out_;
  UniqueFd in_;
};

class Calls {
 public:
  // Rings the bell at each reply. Without a path nobody asks the outside.
  Calls(const std::optional<std::string>& path, const rt::meta::Waits& waits, const Bell& bell);
  Calls(const Calls&) = delete;
  Calls& operator=(const Calls&) = delete;
  ~Calls();

  // What a turn may change of them, and back to it when that is not written: what it took and heard is there for the next.
  struct State;
  [[nodiscard]] State before();
  void go_back(State before);

  // Whether a call of this process has no reply yet, or one that no turn has seen.
  [[nodiscard]] bool is_out() const {
    return !out_.empty();
  }
  // Whether a turn has something to do: a reply is there, or the maker of a call has died.
  [[nodiscard]] bool is_ready() const;
  // Makes no new call from here on.
  void close() {
    is_closed_ = true;
  }

  // Gives the replies that are there to the runs that wait for them.
  void arrive(rt::Tasks& world);
  // Whether a call is out that nobody makes.
  [[nodiscard]] bool is_idle(const rt::Tasks& world) const;
  // Takes what nobody makes, as far as there is room: this process makes it when the turn is written.
  void take(rt::Tasks& world);
  // Makes what the last turn took. Whoever calls this has let go of the lock.
  void go_out();

 private:
  struct Post;
  // A call of this process that is out. No two are the same: a run may drop one and ask again.
  struct Flight {
    std::uint64_t ticket;
    rt::RunId run;
    rt::List<rt::Int> step;
    // Its reply when it is there: the value, or nothing where the call was lost.
    std::optional<std::optional<rt::Data>> came = {};
    [[nodiscard]] bool is(const rt::Outgoing& call) const {
      return call.run == run && call.step == step;
    }
  };

  // A call to be made, with its name for whoever reads that it could not be.
  struct Order {
    std::uint64_t ticket;
    std::string name;
    std::function<void()> make;
  };

  // Takes the replies that the threads have put down.
  void hear();
  [[nodiscard]] bool has_room() const;
  // The lock of the process with this number; nothing while one that lives has it.
  [[nodiscard]] std::optional<Lock> lock_of(rt::Int number) const;

  const std::string path_;
  const rt::meta::Waits& waits_;
  // Where the threads put their replies, which may outlive this process's interest in them.
  std::shared_ptr<Post> post_;
  // The number of this process among those that make calls, and the lock that says that it lives.
  std::optional<rt::Int> own_;
  std::optional<Lock> held_;
  std::vector<Flight> out_;
  // What the last turn took, to be made when it is written.
  std::vector<Order> taken_;
  // The numbers of others by whom a call is out.
  std::vector<rt::Int> others_;
  std::uint64_t last_ = 0;
  bool is_closed_ = false;
};

struct Calls::State {
  std::vector<Flight> out;
  std::vector<Order> taken;
  std::vector<rt::Int> others;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_CALLS_HPP
