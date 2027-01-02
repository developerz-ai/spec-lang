// The `http` library's runtime for C++ (libs/http/real/cpp): the paths of an app, from its manifest.
#include "lib/http/routes.hpp"

#include <algorithm>
#include <array>
#include <charconv>

#include "rt/text.hpp"

namespace lib::http {

namespace {

struct Method {
  std::string_view trigger;
  std::string_view name;
  // Where it has what is not in the path.
  From other;
};
constexpr std::array<Method, 5> kMethods{{{"http.get", "GET", From::query},
                                          {"http.post", "POST", From::body},
                                          {"http.put", "PUT", From::body},
                                          {"http.patch", "PATCH", From::body},
                                          {"http.delete", "DELETE", From::query}}};

constexpr std::array<std::pair<std::string_view, KeyIn>, 3> kKeys{
    {{"http.bearer", KeyIn::bearer}, {"http.cookie", KeyIn::cookie}, {"http.header", KeyIn::header}}};

std::vector<std::string> parts_of(std::string_view path) {
  std::vector<std::string> parts;
  while (!path.empty()) {
    path.remove_prefix(1);
    const std::size_t end = std::min(path.find('/'), path.size());
    parts.emplace_back(path.substr(0, end));
    path.remove_prefix(end);
  }
  return parts;
}

bool is_name(std::string_view part) {
  return part.starts_with('{');
}

// The one argument of a trigger, or nothing.
std::string text_of(const rt::meta::Note& note) {
  return note.args.empty() ? std::string{} : note.args.front().value.text;
}

Route route_of(const rt::meta::Callable& called, const rt::meta::Note& note, const Method& method) {
  Route route{.method = std::string{method.name},
              .path = text_of(note),
              .parts = parts_of(text_of(note)),
              .called = &called,
              .params = {},
              .by = {}};
  for (std::size_t i = 0; i < called.params.size(); ++i) {
    const auto& info = called.params[i];
    const bool is_in_path = std::ranges::find(route.parts, "{" + info.name + "}") != route.parts.end();
    const Param param{&info, is_in_path ? From::path : method.other, i};
    if (info.name == "by") {
      route.by = param;
    } else {
      route.params.push_back(param);
    }
  }
  return route;
}

// What stands where the path of the route has a name; none when it is another path.
std::optional<std::vector<std::pair<std::string, std::string>>> words_of(const Route& route,
                                                                         const std::vector<std::string>& given) {
  if (route.parts.size() != given.size()) return std::nullopt;
  std::vector<std::pair<std::string, std::string>> words;
  for (std::size_t i = 0; i < given.size(); ++i) {
    const std::string& part = route.parts[i];
    if (is_name(part) && !given[i].empty()) {
      words.emplace_back(part.substr(1, part.size() - 2), given[i]);
    } else if (part != given[i]) {
      return std::nullopt;
    }
  }
  return words;
}

}  // namespace

Routes::Routes(const rt::meta::App& app) {
  const auto each = [&](std::string_view param, const auto& take) {
    for (const auto& [name, declarations] : app.params) {
      if (name != param) continue;
      for (const std::string& qualified : declarations) {
        const rt::meta::Callable& called = *app.find(qualified);
        for (const auto& note : called.triggers) {
          if (note.library == "http") take(called, note);
        }
      }
    }
  };
  const auto asked = [&](const rt::meta::Callable& called, const rt::meta::Note& note) {
    const auto method = std::ranges::find(kMethods, note.name, &Method::trigger);
    if (method == kMethods.end()) return;
    all.push_back(route_of(called, note, *method));
    all.back().hides_caller = app.hidden.has(called.qualified, "by");
  };
  each("rules", asked);
  each("queries", asked);
  each("callers", [&](const rt::meta::Callable& called, const rt::meta::Note& note) {
    const auto key = std::ranges::find(kKeys, note.name, &std::pair<std::string_view, KeyIn>::first);
    if (key != kKeys.end()) callers.push_back({key->second, text_of(note), &called});
  });
}

std::optional<std::vector<Found>> Routes::find(std::string_view path) const {
  std::vector<std::string> given;
  for (const std::string& part : parts_of(path)) {
    auto text = decoded(part);
    if (!text) return std::nullopt;
    given.push_back(*std::move(text));
  }
  std::vector<Found> found;
  for (const Route& route : all) {
    if (auto words = words_of(route, given)) found.push_back({&route, *std::move(words)});
  }
  // At the first part in which two paths differ, the one with a word goes before the one with a name.
  const auto names = [](const Found& one) {
    std::vector<bool> names;
    for (const std::string& part : one.route->parts) names.push_back(is_name(part));
    return names;
  };
  std::ranges::stable_sort(found, {}, names);
  return found;
}

std::optional<std::string> decoded(std::string_view text) {
  std::string out;
  for (std::size_t i = 0; i < text.size(); ++i) {
    if (text[i] != '%') {
      out.push_back(text[i]);
      continue;
    }
    unsigned byte = 0;
    const std::string_view digits = text.substr(i + 1, 2);
    const auto read = std::from_chars(digits.data(), digits.data() + digits.size(), byte, 16);
    if (digits.size() != 2 || read.ec != std::errc{} || read.ptr != digits.data() + 2) return std::nullopt;
    out.push_back(static_cast<char>(byte));
    i += 2;
  }
  if (!rt::unicode::is_well_formed(out)) return std::nullopt;
  return out;
}

}  // namespace lib::http
