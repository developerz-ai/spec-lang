// The `http` library's runtime for C++ (libs/http/real/cpp): the document of an app in OpenAPI 3.1.
#include "lib/http/openapi.hpp"

#include <algorithm>
#include <map>

#include "lib/cli/shell.hpp"
#include "lib/http/wire.hpp"

namespace lib::http {

namespace {

using rt::meta::Kind;

// Members and their JSON; one without is left out.
std::string object(const std::vector<std::pair<std::string, std::string>>& members) {
  std::string out;
  for (const auto& [name, json] : members) {
    if (!json.empty()) out += (out.empty() ? "" : ",") + as_json(name) + ":" + json;
  }
  return "{" + out + "}";
}

std::string array(const std::vector<std::string>& items) {
  std::string out;
  for (const std::string& item : items) out += (out.empty() ? "" : ",") + item;
  return "[" + out + "]";
}

std::string json(const std::string& schema) {
  return object({{"application/json", object({{"schema", schema}})}});
}

// What a scheme is called in the document.
std::string scheme(const Caller& caller) {
  if (caller.in == KeyIn::bearer) return "bearer";
  return (caller.in == KeyIn::cookie ? "cookie_" : "header_") + caller.name;
}

std::string security(const std::vector<Caller>& callers) {
  std::vector<std::pair<std::string, std::string>> all;
  for (const Caller& caller : callers) {
    if (caller.in == KeyIn::bearer) {
      all.emplace_back(scheme(caller), object({{"type", as_json("http")}, {"scheme", as_json("bearer")}}));
    } else {
      const std::string in = caller.in == KeyIn::cookie ? "cookie" : "header";
      all.emplace_back(scheme(caller),
                       object({{"type", as_json("apiKey")}, {"in", as_json(in)}, {"name", as_json(caller.name)}}));
    }
  }
  return all.empty() ? "" : object(all);
}

// Whether a request has to say it.
bool is_required(const Param& param) {
  const Kind kind = param.type().kind;
  if (param.from == From::path) return true;
  if (param.from == From::query && (kind == Kind::List || kind == Kind::Set)) return false;
  return !param.info->has_default && kind != Kind::Option;
}

class Document {
 public:
  Document(const rt::meta::Answers& answers, const Routes& routes) : answers_(answers), routes_(routes) {}

  std::string operation(const Route& route) const {
    const auto& called = *std::ranges::find(answers_.calls, route.called->qualified, &rt::meta::Asked::qualified);
    std::vector<std::string> words;
    for (const Param& param : route.params) {
      if (param.from == From::body) continue;
      words.push_back(object({{"name", as_json(param.info->name)},
                              {"in", as_json(param.from == From::path ? "path" : "query")},
                              {"required", is_required(param) ? "true" : "false"},
                              {"schema", called.params.at(param.at)}}));
    }
    return object({{"operationId", as_json(route.called->qualified)},
                   {"summary", route.called->why.empty() ? "" : as_json(route.called->why)},
                   {"parameters", words.empty() ? "" : array(words)},
                   {"requestBody", body(route, called)},
                   {"responses", responses(route, called)},
                   {"security", route.by ? asked(*route.by) : ""}});
  }

 private:
  std::string asked(const Param& by) const {
    std::vector<std::string> any;
    for (const Caller& caller : routes_.callers) any.push_back("{" + as_json(scheme(caller)) + ":[]}");
    if (by.type().kind == Kind::Option) any.emplace_back("{}");
    return array(any);
  }

  static std::string body(const Route& route, const rt::meta::Asked& called) {
    std::vector<std::pair<std::string, std::string>> properties;
    std::vector<std::string> required;
    for (const Param& param : route.params) {
      if (param.from != From::body) continue;
      properties.emplace_back(param.info->name, called.params.at(param.at));
      if (is_required(param)) required.push_back(as_json(param.info->name));
    }
    if (properties.empty()) return "";
    const std::string schema = object({{"type", as_json("object")},
                                       {"properties", object(properties)},
                                       {"required", required.empty() ? "" : array(required)},
                                       {"additionalProperties", "false"}});
    return object({{"required", required.empty() ? "false" : "true"}, {"content", json(schema)}});
  }

  std::string responses(const Route& route, const rt::meta::Asked& called) const {
    std::map<int, std::vector<std::string>> by_status;
    if (!route.params.empty()) by_status[400].emplace_back("BadRequest");
    if (route.by) by_status[401].emplace_back("Unauthorized");
    for (const std::string& name : called.fails) {
      const auto [status, said] = status_of(name, answers_);
      auto& names = by_status[status];
      if (std::ranges::find(names, said) == names.end()) names.push_back(said);
    }
    std::vector<std::pair<std::string, std::string>> all;
    if ((*route.called->result)().kind == Kind::Unit) {
      all.emplace_back("204", object({{"description", as_json("done")}}));
    } else {
      all.emplace_back("200", object({{"description", as_json("what it gave")}, {"content", json(called.result)}}));
    }
    for (const auto& [status, names] : by_status) {
      std::string joined;
      std::vector<std::string> each;
      for (const std::string& name : names) {
        joined += (joined.empty() ? "" : ", ") + name;
        each.push_back(refusal(name));
      }
      const std::string schema = each.size() == 1 ? each.front() : object({{"anyOf", array(each)}});
      all.emplace_back(std::to_string(status), object({{"description", as_json(joined)}, {"content", json(schema)}}));
    }
    return object(all);
  }

  std::string refusal(const std::string& name) const {
    const auto said = std::ranges::find(answers_.errors, name, &rt::meta::ErrorInfo::name);
    const bool is_known = said != answers_.errors.end();
    const bool has_data = is_known && !said->fields.empty();
    const bool is_bad = name == "BadRequest";
    const std::string text = object({{"type", as_json("string")}});
    // A sentence that stops is left out, so nobody is promised one.
    const bool says = is_bad || (is_known && said->says);
    std::vector<std::string> required{as_json("error")};
    if (has_data) required.push_back(as_json("data"));
    return object({{"type", as_json("object")},
                   {"properties", object({{"error", object({{"const", as_json(name)}})},
                                          {"data", has_data ? said->schema : ""},
                                          {"parameter", is_bad ? text : ""},
                                          {"why", says ? text : ""}})},
                   {"required", array(required)}});
  }

  const rt::meta::Answers& answers_;
  const Routes& routes_;
};

}  // namespace

std::string document(const rt::meta::App& app, const rt::meta::Answers& answers, const Routes& routes) {
  const Document document{answers, routes};
  std::vector<std::pair<std::string, std::vector<std::pair<std::string, std::string>>>> paths;
  for (const Route& route : routes.all) {
    auto known = std::ranges::find(paths, route.path, [](const auto& path) { return path.first; });
    if (known == paths.end()) known = paths.insert(paths.end(), {route.path, {}});
    known->second.emplace_back(lower(route.method), document.operation(route));
  }
  std::vector<std::pair<std::string, std::string>> all;
  for (const auto& [path, operations] : paths) all.emplace_back(path, object(operations));
  return object(
             {{"openapi", as_json("3.1.0")},
              {"info", object({{"title", as_json(app.executable)}, {"version", as_json("1")}})},
              {"paths", object(all)},
              {"components", object({{"schemas", answers.schemas}, {"securitySchemes", security(routes.callers)}})}}) +
         "\n";
}

}  // namespace lib::http
