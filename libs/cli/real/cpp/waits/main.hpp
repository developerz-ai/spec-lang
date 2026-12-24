// The `cli` library's runtime for C++ (libs/cli/real/cpp): an app in which something waits. A command does what is due, its
// rule and what is ready, and ends; `serve` stays and does what falls due.
#ifndef LIB_CLI_WAITS_MAIN_HPP
#define LIB_CLI_WAITS_MAIN_HPP

#include "rt/meta.hpp"

namespace lib::cli::waits {

// The process: argv and the environment in, the two streams and an exit code out.
int main(const rt::meta::App& manifest, const rt::meta::Waits& waits, int argc, char** argv);

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_MAIN_HPP
