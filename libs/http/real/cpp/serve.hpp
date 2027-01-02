// The `http` library's runtime for C++ (libs/http/real/cpp): the server. A thread reads each connection and writes its
// answers, and the thread that began it has the world.
#ifndef LIB_HTTP_SERVE_HPP
#define LIB_HTTP_SERVE_HPP

#include <atomic>
#include <cstddef>
#include <functional>
#include <string>
#include <string_view>
#include <vector>

#include "lib/cli/waits/turn.hpp"
#include "lib/http/answer.hpp"
#include "lib/http/log.hpp"
#include "lib/http/wire.hpp"

namespace lib::http {

inline constexpr std::string_view kServe =
    "serve [--host <address>] [--port <number>]  answers requests, at 127.0.0.1:8080 if it is not told where";

cli::Output serve(const cli::waits::App& app, const std::vector<std::string_view>& args);

// What a connection has of the server that let it in.
struct Host {
  std::function<Answer(const Head& head, std::string body, Asked& asked)> answer;
  // The requests that are read and not answered.
  std::atomic<std::size_t>& open;
  const std::atomic<bool>& is_closing;
};

// The requests of one connection, one after the other. Whatever `answer` raises is a 500 to its request. Throws Gone.
void talk(Wire wire, const Host& host);

}  // namespace lib::http

#endif  // LIB_HTTP_SERVE_HPP
