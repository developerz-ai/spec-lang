// The `cli` library's runtime for C++ (libs/cli/real/cpp): the calls of an app, written down for `spec-lang retrace`.
// libs/cli/README.md says what a line holds, for every language.
#ifndef LIB_CLI_LOG_HPP
#define LIB_CLI_LOG_HPP

#include <functional>
#include <optional>
#include <string>

#include "lib/cli/file.hpp"
#include "rt/meta.hpp"

namespace lib::cli {

// A call that ended.
struct Logged {
  const rt::meta::Callable& rule;
  const rt::meta::Args& args;
  // What the rule gave; nothing, and `failed` is the name of the error.
  std::optional<rt::Data> value = {};
  std::string failed = {};
  // The store it read, and the one that took its place.
  std::optional<std::string> read = {};
  std::optional<std::string> wrote = {};
  // The bytes of the world that a missing store is; nothing when it does not fit into one, and then none is ever written.
  std::function<std::optional<std::string>()> initial = {};
};

// Where `<BIN>_LOG` says that the calls go.
class CallLog {
 public:
  explicit CallLog(std::string path);

  // Whether nobody asks for one, or it could be opened.
  [[nodiscard]] bool usable() const noexcept {
    return path_.empty() || static_cast<bool>(fd_);
  }
  // Whoever calls it holds the store's lock. False when the log cannot be written.
  [[nodiscard]] bool add(const rt::meta::App& app, const Logged& call) const;
  // `log calls.log: unwritable`.
  [[nodiscard]] std::string unwritable() const {
    return "log " + path_ + ": unwritable";
  }

 private:
  std::string path_;
  UniqueFd fd_;
};

// What an app says that writes none, when one is asked for.
std::string unlogged(const rt::meta::App& app);

}  // namespace lib::cli

#endif  // LIB_CLI_LOG_HPP
