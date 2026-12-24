// The `http` library's runtime for C++ (libs/http/real/cpp): the server. A thread reads each connection and writes its
// answers, and the thread that began it has the world.
#ifndef LIB_HTTP_SERVE_HPP
#define LIB_HTTP_SERVE_HPP

#include <string_view>
#include <vector>

#include "lib/cli/waits/turn.hpp"

namespace lib::http {

inline constexpr std::string_view kServe = "serve [--host <address>] [--port <number>]";

cli::Output serve(const cli::waits::App& app, const std::vector<std::string_view>& args);

}  // namespace lib::http

#endif  // LIB_HTTP_SERVE_HPP
