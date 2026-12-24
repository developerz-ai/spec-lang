// The `cli` library's runtime for C++ (libs/cli/real/cpp): SIGINT and SIGTERM as something to wait for. They end an app that
// stays, between two turns.
#ifndef LIB_CLI_WAITS_SIGNALS_HPP
#define LIB_CLI_WAITS_SIGNALS_HPP

#include <chrono>

#include "lib/cli/file.hpp"

namespace lib::cli::waits {

class Signals {
 public:
  // Both signals from here on.
  Signals();

  bool came() const;
  // Sleeps so long, or until one comes.
  void sleep(std::chrono::milliseconds time) const;

 private:
  UniqueFd pipe_;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_SIGNALS_HPP
