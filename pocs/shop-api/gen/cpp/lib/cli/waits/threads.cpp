#include "lib/cli/waits/threads.hpp"

#include <atomic>
#include <list>
#include <mutex>
#include <thread>
#include <utility>

namespace lib::cli::waits {

namespace {

struct Kept {
  std::atomic<bool> is_over{false};
  std::thread thread;
};

struct Threads {
  std::mutex mutex;
  std::list<Kept> kept;
};

}  // namespace

void start_thread(std::move_only_function<void()> what) {
  // It is never destroyed: what still runs at the end ends with the process.
  static Threads& threads = *new Threads;
  const std::lock_guard lock{threads.mutex};
  threads.kept.remove_if([](Kept& one) {
    if (!one.is_over) return false;
    one.thread.join();
    return true;
  });
  Kept& one = threads.kept.emplace_back();
  try {
    one.thread = std::thread{[&one, what = std::move(what)]() mutable {
      what();
      // What it holds is gone before anybody hears that it has ended.
      what = nullptr;
      one.is_over = true;
    }};
  } catch (...) {
    threads.kept.pop_back();
    throw;
  }
}

}  // namespace lib::cli::waits
