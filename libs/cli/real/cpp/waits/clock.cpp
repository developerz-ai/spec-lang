// The `cli` library's runtime for C++ (libs/cli/real/cpp): the time of an app in which something waits.
#include "lib/cli/waits/clock.hpp"

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <format>

#include "lib/cli/file.hpp"
#include "lib/cli/waits/turn.hpp"

namespace lib::cli::waits {

namespace {

rt::Time of_ms(std::int64_t ms) {
  return {rt::Int{ms} * rt::Int{1'000'000}};
}

}  // namespace

rt::Time Clock::now() const {
  using std::chrono::milliseconds;
  if (path_.empty()) {
    const auto since = std::chrono::system_clock::now().time_since_epoch();
    return of_ms(std::chrono::floor<milliseconds>(since).count());
  }
  const auto read = read_file(path_);
  std::string digits = read && *read ? **read : std::string{};
  digits.erase(std::ranges::find_if_not(digits, [](char c) { return c >= '0' && c <= '9'; }), digits.end());
  const std::string rest = read && *read ? (*read)->substr(digits.size()) : std::string{};
  if (digits.empty() || digits.size() > 18 || rest.find_first_not_of(" \t\r\n") != std::string::npos) {
    throw Ended{failure("clock " + path_ + ": not a number of milliseconds", kRefused)};
  }
  return of_ms(std::stoll(digits));
}

std::string moment(rt::Time at) {
  using namespace std::chrono;
  // Within the years that a calendar here has.
  const auto ms = static_cast<std::int64_t>(at.n.value() / 1'000'000);
  return std::format("{:%Y-%m-%dT%H:%M:%S}Z", sys_time<milliseconds>{milliseconds{ms}});
}

}  // namespace lib::cli::waits
