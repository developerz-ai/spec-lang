// The `cli` library's runtime for C++ (libs/cli/real/cpp): the time of an app in which something waits.
#ifndef LIB_CLI_WAITS_CLOCK_HPP
#define LIB_CLI_WAITS_CLOCK_HPP

#include <string>

#include "rt/time.hpp"

namespace lib::cli::waits {

// Where the time since 1970-01-01 00:00 UTC comes from, in whole milliseconds.
class Clock {
 public:
  // Without a path it is the system's. With one, a clock that a test of the app sets: the file says the milliseconds since
  // 1970, and is read at each look.
  explicit Clock(std::string path) : path_(std::move(path)) {}

  // Throws Ended when the file says no time.
  rt::Time now() const;

 private:
  std::string path_;
};

// `2025-12-23T00:00:01.000Z`.
std::string moment(rt::Time at);

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_CLOCK_HPP
