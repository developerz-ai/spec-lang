// The `http` library's runtime for C++ (libs/http/real/cpp): what an answer is. libs/http/README.md has the tables.
#ifndef LIB_HTTP_ANSWER_HPP
#define LIB_HTTP_ANSWER_HPP

#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/file.hpp"
#include "rt/meta.hpp"

namespace lib::http {

struct Answer {
  int status = 200;
  // JSON; none for a status that has no body.
  std::optional<std::string> body = {};
  std::vector<std::pair<std::string, std::string>> headers = {};
  // The name of what went wrong, for the log.
  std::string error = {};
};

// The name of a member and its value as JSON.
using Members = std::vector<std::pair<std::string_view, std::string>>;

// A text as JSON.
std::string as_json(std::string_view text);
// `{"error":"Taken", ..}`, with these members after the name.
Answer wrong(int status, std::string_view error, const Members& members = {});
// A request that cannot become a call.
Answer bad(std::string_view why, std::optional<std::string_view> parameter = std::nullopt);
// What a stop is answered with: nothing of it was done, and nobody is told more than that.
Answer stopped();
// The store took nothing, so nothing was done.
Answer unstored(cli::StoreError error);
Answer given(const rt::meta::Type& type, const rt::Data& value);

// What an error of the program is answered with: its status, and the name that is said.
std::pair<int, std::string> status_of(const std::string& name, const rt::meta::Answers& answers);
// With what an app that answers has to say of it.
Answer refused(const rt::Failure& failure, const rt::meta::App& app);

}  // namespace lib::http

#endif  // LIB_HTTP_ANSWER_HPP
