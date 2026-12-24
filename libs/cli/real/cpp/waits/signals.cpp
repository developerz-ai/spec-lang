// The `cli` library's runtime for C++ (libs/cli/real/cpp): SIGINT and SIGTERM as something to wait for.
#include "lib/cli/waits/signals.hpp"

#include <signal.h>

#include <cerrno>
#include <cstring>

#include "lib/cli/waits/turn.hpp"

namespace lib::cli::waits {

namespace {

// Whether one came, and the bell that it rings.
volatile sig_atomic_t came_ = 0;
int bell_end = -1;

extern "C" void on_signal(int) {
  const int before = errno;
  came_ = 1;
  Bell::ring(bell_end);
  errno = before;
}

[[noreturn]] void refuse() {
  throw Ended{failure(std::string{"signals: "} + std::strerror(errno), kRefused)};
}

}  // namespace

Signals::Signals(const Bell& bell) {
  bell_end = bell.end();
  struct sigaction action{};
  action.sa_handler = on_signal;
  action.sa_flags = SA_RESTART;
  sigemptyset(&action.sa_mask);
  if (::sigaction(SIGINT, &action, nullptr) != 0 || ::sigaction(SIGTERM, &action, nullptr) != 0) refuse();
}

bool Signals::came() const {
  return came_ != 0;
}

}  // namespace lib::cli::waits
