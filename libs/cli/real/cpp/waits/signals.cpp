// The `cli` library's runtime for C++ (libs/cli/real/cpp): SIGINT and SIGTERM as something to wait for.
#include "lib/cli/waits/signals.hpp"

#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <unistd.h>

#include <array>
#include <cerrno>
#include <cstring>

#include "lib/cli/waits/turn.hpp"

namespace lib::cli::waits {

namespace {

// Whether one came, and the end of a pipe that then has something to read.
volatile sig_atomic_t came_ = 0;
int other_end = -1;

extern "C" void on_signal(int) {
  const int before = errno;
  came_ = 1;
  // When it cannot take one more byte, there is one to read already.
  [[maybe_unused]] const ssize_t written = ::write(other_end, "!", 1);
  errno = before;
}

[[noreturn]] void refuse() {
  throw Ended{failure(std::string{"signals: "} + std::strerror(errno), kRefused)};
}

}  // namespace

Signals::Signals() {
  std::array<int, 2> ends{};
  if (::pipe(ends.data()) != 0) refuse();
  pipe_ = UniqueFd{ends[0]};
  other_end = ends[1];
  if (::fcntl(other_end, F_SETFL, O_NONBLOCK) != 0) refuse();
  struct sigaction action{};
  action.sa_handler = on_signal;
  action.sa_flags = SA_RESTART;
  sigemptyset(&action.sa_mask);
  if (::sigaction(SIGINT, &action, nullptr) != 0 || ::sigaction(SIGTERM, &action, nullptr) != 0) refuse();
}

bool Signals::came() const {
  return came_ != 0;
}

void Signals::sleep(std::chrono::milliseconds time) const {
  struct pollfd readable{.fd = pipe_.get(), .events = POLLIN, .revents = 0};
  if (::poll(&readable, 1, static_cast<int>(time.count())) < 0 && errno != EINTR) refuse();
}

}  // namespace lib::cli::waits
