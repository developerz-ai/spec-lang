// The `http` library's runtime for C++ (libs/http/real/cpp): the paths of an app, from its manifest. That a path has one
// rule, that its names are parameters and that a word can say each of them, `spec-lang build` has seen to.
#ifndef LIB_HTTP_ROUTES_HPP
#define LIB_HTTP_ROUTES_HPP

#include <cstddef>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "rt/meta.hpp"

namespace lib::http {

// Where a request has the value of a parameter.
enum class From { path, query, body };

struct Param {
  const rt::meta::Param* info;
  From from;
  // Its place among those of the call.
  std::size_t at;

  const rt::meta::Type& type() const {
    return (*info->type)();
  }
};

// What answers one method of one path.
struct Route {
  std::string method;
  // As the program has it, `/orders/{id}`, and what stands between its slashes.
  std::string path;
  std::vector<std::string> parts;
  const rt::meta::Callable* called;
  // All but the caller, `by`.
  std::vector<Param> params;
  std::optional<Param> by;
  // It has a label, so no line of the log says who asks.
  bool hides_caller = false;

  // A question changes nothing.
  bool reads() const {
    return !called->rule || !called->writes;
  }
};

// Which header has the key of a caller.
enum class KeyIn { bearer, cookie, header };

// A `fn` that says whose a key is, and the name of the cookie or the header.
struct Caller {
  KeyIn in;
  std::string name;
  const rt::meta::Callable* who;
};

// A route, and what stands where its path has a name, decoded.
struct Found {
  const Route* route;
  std::vector<std::pair<std::string, std::string>> words;
};

struct Routes {
  explicit Routes(const rt::meta::App& app);

  // What answers the path by some method, the one that is meant first; none at all for a path that is no text.
  std::optional<std::vector<Found>> find(std::string_view path) const;

  std::vector<Route> all;
  std::vector<Caller> callers;
};

// Percent-encoded UTF-8 as text; none when it is none.
std::optional<std::string> decoded(std::string_view text);

}  // namespace lib::http

#endif  // LIB_HTTP_ROUTES_HPP
