// The threads of an app. Nobody lets go of one: glibc still reads from a thread that it has detached, and one that ends in
// that moment takes the whole process with it (sourceware bug 19951). So each is kept, and joined once it has ended.
#ifndef LIB_CLI_WAITS_THREADS_HPP
#define LIB_CLI_WAITS_THREADS_HPP

#include <functional>

namespace lib::cli::waits {

// First joins those that have ended. Throws std::system_error when there is no room for one more.
void start_thread(std::move_only_function<void()> what);

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_THREADS_HPP
