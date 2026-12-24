// The `cli` library's runtime for C++ (libs/cli/real/cpp): SIGINT and SIGTERM as something to wait for. They end an app that
// stays, between two turns.
#ifndef LIB_CLI_WAITS_SIGNALS_HPP
#define LIB_CLI_WAITS_SIGNALS_HPP

#include "lib/cli/waits/calls.hpp"

namespace lib::cli::waits {

class Signals {
 public:
  // Both signals from here on; each rings the bell.
  explicit Signals(const Bell& bell);

  [[nodiscard]] bool came() const;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_SIGNALS_HPP
