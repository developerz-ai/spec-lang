// The `http` library's runtime for C++ (libs/http/real/cpp): a line for each request on standard error. It has no value that
// somebody sent but who they are, so none with a label.
#ifndef LIB_HTTP_LOG_HPP
#define LIB_HTTP_LOG_HPP

#include <chrono>
#include <string>

#include "lib/http/desk.hpp"

namespace lib::http {

// What is known of a request when it is answered.
struct Asked {
  std::string method = "-";
  // The path as the program has it, and what that calls.
  const Route* route = nullptr;
  std::string by = {};
  std::string stop = {};
  std::chrono::system_clock::time_point at = std::chrono::system_clock::now();
  Clock::time_point began = Clock::now();
};

void note(const Asked& asked, const Answer& answer);

}  // namespace lib::http

#endif  // LIB_HTTP_LOG_HPP
