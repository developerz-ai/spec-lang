// The `http` library's runtime for C++ (libs/http/real/cpp): what a request says, before anything runs.
#include "lib/http/request.hpp"

#include <algorithm>
#include <cstddef>
#include <map>

#include "lib/cli/codec.hpp"
#include "lib/cli/json.hpp"
#include "rt/text.hpp"

namespace lib::http {

namespace {

using cli::Json;
using rt::meta::Kind;
using rt::meta::Type;

// What a request carries, each by its name.
struct Said {
  const std::vector<std::pair<std::string, std::string>>& path;
  std::vector<std::pair<std::string, std::vector<std::string>>> query;
  Json body;
};

[[noreturn]] void refuse(std::string_view why, std::optional<std::string_view> parameter = std::nullopt) {
  throw Refused{bad(why, parameter)};
}

std::string replaced(std::string text, std::string_view what, std::string_view by) {
  for (std::size_t at = text.find(what); at != std::string::npos; at = text.find(what, at + by.size())) {
    text.replace(at, what.size(), by);
  }
  return text;
}

Json string_of(std::string text) {
  Json json = Json::of(Json::Kind::String);
  json.string = std::move(text);
  return json;
}

// What a word says for the type: a word for a number is one of JSON, any other is a string.
Json word_of(const Type& type, const std::string& word) {
  if (type.kind == Kind::Option) return word_of((*type.args.at(0))(), word);
  if (type.kind == Kind::Bool && (word == "true" || word == "false")) {
    Json json = Json::of(Json::Kind::Bool);
    json.boolean = word == "true";
    return json;
  }
  if (type.kind == Kind::Int && word != "-0" && !word.empty() &&
      word.find_first_not_of("-0123456789") == std::string::npos) {
    if (auto number = cli::read_json(word)) return *std::move(number);
  }
  return string_of(word);
}

const std::vector<std::string>* words_of(const Said& said, const std::string& name) {
  const auto found = std::ranges::find(said.query, name, &std::pair<std::string, std::vector<std::string>>::first);
  return found == said.query.end() ? nullptr : &found->second;
}

// What the request says of the parameter; none when it says nothing.
std::optional<Json> given(const Param& param, const Said& said) {
  const std::string& name = param.info->name;
  const Type& type = param.type();
  switch (param.from) {
    case From::path:
      return word_of(type, std::ranges::find(said.path, name, &std::pair<std::string, std::string>::first)->second);
    case From::body: {
      const Json* member = said.body.get(name);
      return member == nullptr ? std::nullopt : std::optional{*member};
    }
    case From::query:
      break;
  }
  const auto* words = words_of(said, name);
  if (type.kind == Kind::List || type.kind == Kind::Set) {
    if (words == nullptr && param.info->has_default) return std::nullopt;
    Json list = Json::of(Json::Kind::Array);
    const Type& of = (*type.args.at(0))();
    if (words != nullptr) {
      for (const std::string& word : *words) list.items.push_back(word_of(of, word));
    }
    return list;
  }
  if (words == nullptr) return std::nullopt;
  if (words->size() > 1) refuse("given twice", name);
  return word_of(type, words->front());
}

std::optional<rt::Data> argument(const Param& param, const Said& said) {
  const std::string& name = param.info->name;
  const Type& type = param.type();
  if (const auto json = given(param, said)) {
    try {
      return cli::decode_asked(type, *json, name);
    } catch (const cli::Unfit& unfit) {
      refuse(unfit.why, unfit.at);
    }
  }
  if (param.info->has_default) return std::nullopt;
  if (type.kind == Kind::Option) return rt::Data::none();
  refuse(cli::missing(type), name);
}

void expect_known(const Route& route, const std::string& name, From from) {
  const bool is_known = std::ranges::any_of(
      route.params, [&](const Param& param) { return param.info->name == name && param.from == from; });
  if (!is_known) refuse("no parameter of this request", name);
}

bool is_letter_or_digit(char c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9');
}

std::optional<std::string> bearer(const Head& head) {
  const std::string said = head.header("authorization").value_or("");
  if (lower(said).rfind("bearer ", 0) != 0) return std::nullopt;
  const std::string key = said.substr(std::min(said.find_first_not_of(' ', 6), said.size()));
  const auto fits = [](char c) {
    return is_letter_or_digit(c) || std::string_view{"-._~+/="}.contains(c);
  };
  return !key.empty() && std::ranges::all_of(key, fits) ? std::optional{key} : std::nullopt;
}

std::optional<std::string> cookie(const Head& head, const std::string& name) {
  std::vector<std::string> values;
  for (const auto& [header, value] : head.headers) {
    if (header != "cookie") continue;
    for (std::string_view rest = value; !rest.empty();) {
      const std::size_t end = std::min(rest.find(';'), rest.size());
      const std::string_view pair = trimmed(rest.substr(0, end));
      if (pair.starts_with(name) && pair.substr(name.size()).starts_with('='))
        values.emplace_back(pair.substr(name.size() + 1));
      rest.remove_prefix(std::min(end + 1, rest.size()));
    }
  }
  const auto fits = [](char c) {
    return c > 0x20 && c < 0x7f && !std::string_view{"\",;\\"}.contains(c);
  };
  // One that stands twice was put there by somebody else.
  if (values.size() != 1 || values.front().empty() || !std::ranges::all_of(values.front(), fits)) return std::nullopt;
  return values.front();
}

std::optional<std::string> own_header(const Head& head, const std::string& name) {
  auto value = head.header(lower(name));
  const auto fits = [](char c) {
    return c >= 0x20 && c < 0x7f;
  };
  return value && !value->empty() && std::ranges::all_of(*value, fits) ? value : std::nullopt;
}

// `?tag=a&tag=b`, by name.
std::vector<std::pair<std::string, std::vector<std::string>>> read_query(std::string_view text) {
  std::vector<std::pair<std::string, std::vector<std::string>>> all;
  // Where each name stands: whoever asks may have thousands.
  std::map<std::string, std::size_t> places;
  // A `+` is a space, as a form sends it.
  const auto read = [](std::string_view word) {
    std::string spaced{word};
    std::ranges::replace(spaced, '+', ' ');
    auto said = decoded(spaced);
    if (!said) refuse("the query string is not UTF-8, percent-encoded");
    return *std::move(said);
  };
  while (!text.empty()) {
    const std::string_view pair = text.substr(0, text.find('&'));
    text.remove_prefix(std::min(pair.size() + 1, text.size()));
    if (pair.empty()) continue;
    const std::size_t end = std::min(pair.find('='), pair.size());
    const std::string name = read(pair.substr(0, end));
    std::string value = read(pair.substr(std::min(end + 1, pair.size())));
    const auto [place, is_new] = places.try_emplace(name, all.size());
    if (is_new) all.push_back({name, {}});
    all[place->second].second.push_back(std::move(value));
  }
  return all;
}

// The members of a body; one that is not there has none.
Json read_body(const std::string& bytes) {
  if (bytes.empty()) return Json::of(Json::Kind::Object);
  if (!rt::unicode::is_well_formed(bytes)) refuse("the body is not UTF-8");
  auto json = cli::read_json(bytes);
  if (json && json->kind == Json::Kind::Object) return *std::move(json);
  if (json) refuse("the body is not a JSON object");
  switch (json.error()) {
    case cli::Problem::twice:
      refuse("an object of the body has a key twice");
    case cli::Problem::deep:
      refuse("the body has more than 64 arrays and objects one in another");
    case cli::Problem::syntax:
      break;
  }
  refuse("the body is not JSON");
}

}  // namespace

std::pair<std::string, std::string> target_of(std::string_view target) {
  target = target.substr(0, target.find('#'));
  const std::size_t end = std::min(target.find('?'), target.size());
  std::string_view path = target.substr(0, end);
  const std::string query{target.substr(std::min(end + 1, target.size()))};
  std::vector<std::string_view> parts;
  for (bool is_last = false; !is_last;) {
    path.remove_prefix(std::min<std::size_t>(1, path.size()));
    const std::size_t size = std::min(path.find_first_of("/\\"), path.size());
    is_last = size == path.size();
    const std::string word = replaced(lower(path.substr(0, size)), "%2e", ".");
    if (word == ".." && !parts.empty()) parts.pop_back();
    if (word != "." && word != "..") {
      parts.push_back(path.substr(0, size));
    } else if (is_last) {
      parts.emplace_back();
    }
    path.remove_prefix(size);
  }
  std::string own;
  for (const std::string_view part : parts) own += "/" + std::string{part};
  return {own.empty() ? "/" : own, query};
}

rt::meta::Args arguments(const Route& route, const Sent& sent, std::optional<rt::Data> by) {
  const Said said{.path = sent.path, .query = read_query(sent.query), .body = read_body(sent.body)};
  for (const auto& [name, words] : said.query) expect_known(route, name, From::query);
  for (const auto& [name, value] : said.body.entries) expect_known(route, name, From::body);
  rt::meta::Args all(route.called->params.size());
  for (const Param& param : route.params) all[param.at] = argument(param, said);
  if (by) all[route.by->at] = *std::move(by);
  return all;
}

bool is_json(const Head& head) {
  const std::string said = lower(head.header("content-type").value_or(""));
  const std::string_view kind{said};
  const std::size_t end = kind.find(';');
  if (trimmed(kind.substr(0, end)) != "application/json") return false;
  if (end == std::string_view::npos) return true;
  const std::string_view more = kind.substr(end + 1);
  const std::size_t is = more.find('=');
  if (is == std::string_view::npos || trimmed(more.substr(0, is)) != "charset") return false;
  const std::string_view charset = trimmed(more.substr(is + 1));
  return charset == "utf-8" || charset == "\"utf-8\"";
}

bool is_of_another_site(const Head& head) {
  const auto origin = head.header("origin");
  if (!origin) return false;
  std::string_view site = *origin;
  for (const std::string_view scheme : {"https://", "http://"}) {
    if (!site.starts_with(scheme)) continue;
    site.remove_prefix(scheme.size());
    break;
  }
  return head.header("host") != site;
}

std::optional<std::pair<const Caller*, std::string>> key_of(const std::vector<Caller>& callers, const Head& head) {
  for (const Caller& caller : callers) {
    auto key = caller.in == KeyIn::bearer   ? bearer(head)
               : caller.in == KeyIn::cookie ? cookie(head, caller.name)
                                            : own_header(head, caller.name);
    if (key) return std::pair{&caller, *std::move(key)};
  }
  return std::nullopt;
}

}  // namespace lib::http
