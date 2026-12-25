// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store of an app in which something waits. The app's states as
// in any store, then the kernel's under one key. One that stays though nothing waits in it has a store like any other.
#ifndef LIB_CLI_WAITS_FORM_HPP
#define LIB_CLI_WAITS_FORM_HPP

#include <optional>
#include <string>
#include <utility>

#include "lib/cli/waits/turn.hpp"

namespace lib::cli::waits {

// The bytes of a world and of what waits in it. Throws Ended when the store cannot hold them.
std::string dump(const App& app, Held& held);
// What a turn can change beside the time; nothing for what the store cannot hold.
std::optional<std::string> beside(const App& app, Held& held);
// Reads the store's bytes into a machine that is at its beginning. Throws Ended when they are none of the program's.
void load(const App& app, Held& held, const std::string& bytes);

}  // namespace lib::cli::waits

#endif  // LIB_CLI_WAITS_FORM_HPP
