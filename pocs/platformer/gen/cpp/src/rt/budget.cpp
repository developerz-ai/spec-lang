// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/budget.hpp"

#include <pthread.h>

#include <memory>
#include <system_error>

#include "rt/halt.hpp"

namespace rt::budget {

namespace {
// Room for kDepth calls of any size a generated function has; address space, used only when touched.
constexpr std::size_t kStack = std::size_t{512} << 20;

void require(int error, const char* what) {
  if (error != 0) throw std::system_error{error, std::generic_category(), what};
}

// std::thread cannot say how large its stack is; POSIX threads can.
class StackSize {
 public:
  explicit StackSize(std::size_t bytes) {
    require(pthread_attr_init(&attributes_), "pthread_attr_init");
    require(pthread_attr_setstacksize(&attributes_, bytes), "pthread_attr_setstacksize");
  }
  ~StackSize() {
    pthread_attr_destroy(&attributes_);
  }
  StackSize(const StackSize&) = delete;
  StackSize& operator=(const StackSize&) = delete;
  const pthread_attr_t* get() const {
    return &attributes_;
  }

 private:
  pthread_attr_t attributes_;
};

struct Work {
  const std::function<void()>& run;
  std::exception_ptr thrown = nullptr;
};

void* deep(void* argument) {
  Work& work = *static_cast<Work*>(argument);
  calls_left = kDepth;
  try {
    work.run();
  } catch (...) {
    work.thrown = std::current_exception();
  }
  return nullptr;
}
}  // namespace

void refill() {
  turns_left = kTurns;
}

void with_stack(const std::function<void()>& work) {
  const StackSize size{kStack};
  Work deep_work{work};
  pthread_t thread;
  require(pthread_create(&thread, size.get(), deep, &deep_work), "pthread_create");
  require(pthread_join(thread, nullptr), "pthread_join");
  if (deep_work.thrown) std::rethrow_exception(deep_work.thrown);
}

void out_of_turns() {
  throw Stop{"E-RUNTIME", "the evaluation budget ran out (a loop that does not end?)"};
}

void too_deep() {
  throw Stop{"E-RUNTIME", "the calls are nested too deep (a recursion that does not end?)"};
}

}  // namespace rt::budget
