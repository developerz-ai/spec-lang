// Projected by hand from the Lock rule of docs/contract.md section 3, for @store (src/apps/cpp.slg). Stand-in for spec-lang build output; change the spec, not this file.
#include "todo/store/lock.hpp"

#include <fcntl.h>
#include <sys/file.h>

#include <algorithm>
#include <cerrno>
#include <cstdint>
#include <random>
#include <thread>

namespace todo::store {

namespace {

// The pause before the second try. Each after it is twice as long, up to the longest.
constexpr std::chrono::microseconds kFirstPause{1'000};
constexpr std::chrono::microseconds kLongestPause{50'000};

}  // namespace

std::expected<Lock, StoreError> acquire(const std::string& lock_path, LockMode mode,
                                        std::chrono::milliseconds patience) {
  const int access = mode == LockMode::Exclusive ? O_RDWR : O_RDONLY;
  UniqueFd fd(::open(lock_path.c_str(), access | O_CREAT | O_CLOEXEC, 0666));
  if (!fd) {
    return std::unexpected(StoreError::Unwritable);
  }
  const int operation = (mode == LockMode::Exclusive ? LOCK_EX : LOCK_SH) | LOCK_NB;
  const auto deadline = std::chrono::steady_clock::now() + patience;
  std::minstd_rand chance{std::random_device{}()};
  std::chrono::microseconds pause = kFirstPause;
  for (;;) {
    if (::flock(fd.get(), operation) == 0) {
      return Lock(std::move(fd));
    }
    if (errno == EINTR) {
      continue;
    }
    if (errno != EWOULDBLOCK) {
      return std::unexpected(StoreError::Unwritable);
    }
    const auto left =
        std::chrono::duration_cast<std::chrono::microseconds>(deadline - std::chrono::steady_clock::now());
    if (left.count() <= 0) {
      return std::unexpected(StoreError::Contended);
    }
    // A random part, from half to all, so that those who wait do not all try at once.
    std::uniform_int_distribution<std::int64_t> part(pause.count() / 2, pause.count());
    std::this_thread::sleep_for(std::min(std::chrono::microseconds{part(chance)}, left));
    pause = std::min(2 * pause, kLongestPause);
  }
}

}  // namespace todo::store
