// The `cli` library's runtime for C++ (libs/cli/real/cpp): what a user of the shell sees, whatever the app does.
#ifndef LIB_CLI_SHELL_HPP
#define LIB_CLI_SHELL_HPP

#include <exception>
#include <optional>
#include <string>
#include <string_view>

#include "lib/cli/file.hpp"
#include "rt/meta.hpp"

namespace lib::cli {

// What one run gave: both streams as bytes, and the exit code.
struct Output {
  std::string out;
  std::string err;
  int code = 0;
};

// Exit codes: a rule refused, a usage error, the store.
inline constexpr int kRefused = 1;
inline constexpr int kUsage = 2;
inline constexpr int kStore = 3;

Output failure(std::string_view message, int code);
// `NotPaid: ticket 2 is not paid`: the name of the error, and what the program has to say of it.
Output refused(const rt::meta::App& app, const rt::Failure& failure);
// A bug of a runtime, by its type alone, for a message can have a value in it: an address, a header, a body.
std::string bug_of(const std::exception& raised);
Output store_failure(StoreError error, const std::string& path);

// `@store(file(path))`: the path, or nothing when the app keeps no store.
std::optional<std::string> store_file(const rt::meta::App& app);
// What `<BIN>_<NAME>` says, `BOOK_SHELF_STORE` for `@bin("book-shelf")`; empty when it is not set.
std::string variable(const rt::meta::App& app, std::string_view name);

// The streams of the process, and its exit code.
int finish(const Output& result);

}  // namespace lib::cli

#endif  // LIB_CLI_SHELL_HPP
