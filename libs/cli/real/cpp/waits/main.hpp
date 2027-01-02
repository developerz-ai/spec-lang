// The `cli` library's runtime for C++ (libs/cli/real/cpp): an app in which something waits. A command does what is due, its
// rule and what is ready, and ends when the calls to the outside that it makes are answered; `serve` stays and does what falls
// due.
#ifndef LIB_CLI_WAITS_MAIN_HPP
#define LIB_CLI_WAITS_MAIN_HPP

#include <chrono>
#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "lib/cli/waits/turn.hpp"
#include "rt/meta.hpp"

namespace lib::cli::waits {

// A command that no rule of the program is.
struct Own {
  std::string name;
  // Its line in `--help`: with its arguments, and what it does.
  std::string usage;
  std::function<Output(const App&, const std::vector<std::string_view>&)> run;
};

// The process: argv and the environment in, the two streams and an exit code out.
int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv);
// The same with these commands beside those of the program.
int main_of(const rt::meta::App& manifest, const rt::meta::Waits& waits, const std::vector<Own>& own, int argc,
            char** argv);

// The pause of whoever stays between two tries of a store that cannot be written: a disk may have room again.
inline constexpr std::chrono::milliseconds kPause{1'000};

// How long it waits for the calls to the outside that are out when it was told to end.
inline constexpr std::chrono::milliseconds kLast{5'000};

// How long until then, none of the milliseconds cut off, one second at most: then the clock and the file are looked at.
std::chrono::milliseconds until(rt::Time now, const std::optional<rt::Time>& next);

// Says on standard error that what was due did not fit into one turn, and when all of it was done.
class Late {
 public:
  void say(const Left& left);

 private:
  std::size_t fell_ = 0;
  bool is_behind_ = false;
};

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_MAIN_HPP
