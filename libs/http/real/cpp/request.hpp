// The `http` library's runtime for C++ (libs/http/real/cpp): what a request says, before anything runs: the arguments of a
// call, or the answer that it is wrong, which is thrown.
#ifndef LIB_HTTP_REQUEST_HPP
#define LIB_HTTP_REQUEST_HPP

#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/json.hpp"
#include "lib/http/routes.hpp"
#include "lib/http/wire.hpp"

namespace lib::http {

// A request cannot become a call.
struct Refused {
  Answer answer;
};

// The path of a request, and what stands behind its `?`. `.` and `..` lead where a browser takes them.
std::pair<std::string, std::string> target_of(std::string_view target);

// What a request carries, each by its name.
struct Said {
  std::vector<std::pair<std::string, std::string>> path = {};
  // `?tag=a&tag=b`.
  std::vector<std::pair<std::string, std::vector<std::string>>> query = {};
  cli::Json body = cli::Json::of(cli::Json::Kind::Object);
};

// Throws Refused, as the two below.
std::vector<std::pair<std::string, std::vector<std::string>>> read_query(std::string_view text);
// The members of a body; one that is not there has none.
cli::Json read_body(const std::string& bytes);
// The arguments of the call by their places, that of the caller as it is given; nothing for one that takes its default.
rt::meta::Args arguments(const Route& route, const Said& said, std::optional<rt::Data> by);

bool is_json(const Head& head);
// A browser says of which site the page is that sends it.
bool is_of_another_site(const Head& head);
// The first caller whose key the request has, and that key.
std::optional<std::pair<const Caller*, std::string>> key_of(const std::vector<Caller>& callers, const Head& head);

}  // namespace lib::http

#endif  // LIB_HTTP_REQUEST_HPP
