// The `http` library's runtime for C++ (libs/http/real/cpp): what an answer is.
#include "lib/http/answer.hpp"

#include <algorithm>
#include <cstddef>

#include "lib/cli/codec.hpp"

namespace lib::http {

namespace {

std::string json(const rt::meta::Type& type, const rt::Data& value) {
  std::string out;
  cli::encode(out, type, value, cli::Digits::all);
  return out;
}

}  // namespace

std::string as_json(std::string_view text) {
  std::string out;
  cli::quote(out, text);
  return out;
}

Answer wrong(int status, std::string_view error, const Members& members) {
  std::string body = "{\"error\":" + as_json(error);
  for (const auto& [name, value] : members) body += "," + as_json(name) + ":" + value;
  body += "}";
  Answer answer{.status = status, .body = std::move(body), .error = std::string{error}};
  // Whoever is told so may ask again after a second.
  if (status == 503) answer.headers.emplace_back("Retry-After", "1");
  return answer;
}

Answer bad(std::string_view why, std::optional<std::string_view> parameter) {
  Members members;
  if (parameter) members.emplace_back("parameter", as_json(*parameter));
  members.emplace_back("why", as_json(why));
  return wrong(400, "BadRequest", members);
}

Answer stopped() {
  return wrong(500, "Stopped");
}

Answer unstored(cli::StoreError error) {
  return error == cli::StoreError::Full ? wrong(507, "Full") : wrong(503, "Contended");
}

Answer given(const rt::meta::Type& type, const rt::Data& value) {
  if (type.kind == rt::meta::Kind::Unit) return {.status = 204};
  return {.status = 200, .body = json(type, value)};
}

std::pair<int, std::string> status_of(const std::string& name, const rt::meta::Answers& answers) {
  const auto own = std::ranges::find(answers.errors, name, &rt::meta::ErrorInfo::name);
  if (own != answers.errors.end() && own->status) return {*own->status, name};
  if (name == "Missing" || name == "NotFound") return {404, "NotFound"};
  if (name == "Forbidden") return {403, name};
  if (name == "Contended") return {503, name};
  return {409, name};
}

Answer refused(const rt::Failure& failure, const rt::meta::App& app) {
  const auto& answers = app.answers.value();
  const auto [status, said] = status_of(failure.name, answers);
  Members members;
  const auto error = std::ranges::find(answers.errors, said, &rt::meta::ErrorInfo::name);
  if (error != answers.errors.end() && !error->fields.empty()) {
    const auto values = error->data(failure);
    std::string data;
    for (std::size_t i = 0; i < values.size(); ++i) {
      const auto& field = error->fields.at(i);
      data += (i == 0 ? "{" : ",") + as_json(field.name) + ":" + json((*field.type)(), values[i]);
    }
    members.emplace_back("data", data + "}");
  }
  if (const auto sentence = app.sentence_of(failure)) members.emplace_back("why", as_json(*sentence));
  return wrong(status, said, members);
}

}  // namespace lib::http
