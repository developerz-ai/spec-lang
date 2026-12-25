// The `cli` library's runtime for C++ (libs/cli/real/cpp): who sends the lines of what waits. They are in the store until
// they were sent, and one process sends at a time: none is lost, and one comes twice only when its sender is killed
// between the two.
#ifndef LIB_CLI_WAITS_SENDER_HPP
#define LIB_CLI_WAITS_SENDER_HPP

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "lib/cli/waits/turn.hpp"

namespace lib::cli::waits {

class Sender {
 public:
  // The bell rings at each reply from the outside.
  Sender(const App& app, const Bell& bell, std::chrono::milliseconds patience = kPatience)
      : app_(app), turns_(app, bell, patience) {}

  // Takes the place, `<path>.out.lock`, for as long as the process lives. Whoever is told to end while it waits for the
  // place goes without it.
  void stay(const std::function<bool()>& is_told);
  // A turn of the app, which takes out what was said and is there still; it is the sender after it when there is something
  // to send and nobody else is.
  Left turn(const std::vector<Request*>& requests);
  // Whoever stayed and was told to end takes out what was said and is there still. For that it waits as long as a command
  // does; after it, or where the store takes no write, the next one says it again.
  void finish();
  // Sends what the last turn left, and what others left meanwhile, unless another process does. Whoever stays is given
  // what the store did not let go of, and comes with it again.
  std::vector<std::string> send(std::vector<std::string> lines);

  Turns& turns() {
    return turns_;
  }

 private:
  // Takes the lines out that were sent; those that are left.
  std::vector<std::string> sent(std::size_t count);

  const App& app_;
  Turns turns_;
  std::optional<Lock> place_;
  bool stays_ = false;
  // So many of the kept lines, the first, were sent and are there still, for the store took no write.
  std::size_t said_ = 0;
};

// Lines on standard output, in one write. Throws Ended when nobody reads it any more.
void say(const std::vector<std::string>& lines);

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_SENDER_HPP
