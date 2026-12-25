// The `http` library's runtime for C++ (libs/http/real/cpp): one request to another machine and its reply, on a connection of
// its own. libs/http/README.md, "How a call leaves", says it for every language.
#ifndef LIB_HTTP_CALLS_CLIENT_HPP
#define LIB_HTTP_CALLS_CLIENT_HPP

#include <functional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace lib::http {

struct Request {
  std::string method;
  bool is_secure = true;
  // As the address has it, an IPv6 one in its brackets.
  std::string host;
  int port = 443;
  // The path and the query.
  std::string target;
  // All that leave but `Host`, in their order.
  std::vector<std::pair<std::string, std::string>> headers;
  std::string body;
  // Whether a machine that not everybody reaches may be asked.
  bool is_inside = false;
};

struct Reply {
  int status;
  std::string body;
};

// No reply came, for the reason that this word says.
struct Lost {
  std::string_view why;
};

// The addresses of a name, none where it has none.
using Resolve = std::function<std::vector<std::string>(const std::string& host)>;
std::vector<std::string> by_system(const std::string& host);

// Throws Lost for every end without a reply.
Reply exchange(const Request& request, const Resolve& resolve = by_system);

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_CLIENT_HPP
