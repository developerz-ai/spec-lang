// The `http` library's runtime for C++ (libs/http/real/cpp): a line for each request on standard error.
#include "lib/http/log.hpp"

#include <unistd.h>

#include <format>

namespace lib::http {

void note(const Asked& asked, const Answer& answer) {
  const auto at = std::chrono::floor<std::chrono::milliseconds>(asked.at);
  const std::chrono::duration<double, std::milli> took = Clock::now() - asked.began;
  std::string line = std::format("{{\"at\":\"{:%Y-%m-%dT%H:%M:%S}Z\",\"method\":{}", at, as_json(asked.method));
  const auto member = [&](std::string_view name, const std::string& json) {
    line += std::format(",\"{}\":{}", name, json);
  };
  if (asked.route != nullptr) {
    member("path", as_json(asked.route->path));
    member("call", as_json(asked.route->called->qualified));
  }
  if (!asked.by.empty()) member("by", asked.by);
  member("status", std::to_string(answer.status));
  if (!answer.error.empty()) member("error", as_json(answer.error));
  if (!asked.stop.empty()) member("stop", as_json(asked.stop));
  member("ms", std::format("{:.1f}", took.count()));
  // One write, so that no line stands in another. Whoever reads them may be gone, and the answers go on.
  cli::write_all(STDERR_FILENO, line + "}\n");
}

}  // namespace lib::http
