#include "rt/url.hpp"

#include <optional>
#include <string_view>
#include <utility>

namespace rt {

namespace {
using View = std::string_view;

// `a` and `b` of `a?b`.
std::pair<View, std::optional<View>> parted(View text, char at) {
  const auto sign = text.find(at);
  if (sign == View::npos) return {text, std::nullopt};
  return {text.substr(0, sign), text.substr(sign + 1)};
}

Option<Text> text_of(std::optional<View> part) {
  return part ? some(Text{*part}) : Option<Text>{};
}

// `ada@a.example:81/b` of `https://ada@a.example:81/b?c#d`.
View behind_scheme(const Url& url) {
  const View before = parted(parted(url.text, '#').first, '?').first;
  return before.substr(before.find("://") + 3);
}

// The host, and the port as it is written.
std::pair<View, std::optional<View>> place(const Url& url) {
  View both = parted(behind_scheme(url), '/').first;
  if (const auto user = both.rfind('@'); user != View::npos) both.remove_prefix(user + 1);
  // The colons of `[::1]` are its own.
  const auto colon = both.rfind(':');
  if (colon == View::npos || both.back() == ']') return {both, std::nullopt};
  return {both.substr(0, colon), both.substr(colon + 1)};
}
}  // namespace

Text scheme(const Url& url) {
  return Text{parted(url.text, ':').first};
}

Text host(const Url& url) {
  return Text{place(url).first};
}

Option<Int> port(const Url& url) {
  const auto digits = place(url).second;
  if (!digits) return {};
  int n = 0;
  for (const char digit : *digits) n = n * 10 + (digit - '0');
  return some(Int{n});
}

Text path(const Url& url) {
  const View rest = behind_scheme(url);
  const auto slash = rest.find('/');
  return slash == View::npos ? Text{} : Text{rest.substr(slash)};
}

Option<Text> query(const Url& url) {
  return text_of(parted(parted(url.text, '#').first, '?').second);
}

Option<Text> fragment(const Url& url) {
  return text_of(parted(url.text, '#').second);
}

}  // namespace rt
