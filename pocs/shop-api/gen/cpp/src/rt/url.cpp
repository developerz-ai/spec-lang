// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/url.hpp"

#include <algorithm>
#include <optional>
#include <ranges>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>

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

// Whether a text is written as a literal of an address has it.
namespace {
bool has(View text, View these) {
  return text.find_first_of(these) != View::npos;
}

bool every(View text, bool (*is)(char)) {
  return std::ranges::all_of(text, is);
}
constexpr bool is_digit(char c) {
  return c >= '0' && c <= '9';
}
constexpr bool is_hex(char c) {
  return is_digit(c) || (c >= 'a' && c <= 'f');
}
constexpr bool is_small(char c) {
  return c >= 'a' && c <= 'z';
}
constexpr bool is_scheme(char c) {
  return is_small(c) || is_digit(c) || c == '+' || c == '-' || c == '.';
}

std::vector<View> split(View text, char at) {
  std::vector<View> parts;
  for (;;) {
    const auto [part, rest] = parted(text, at);
    parts.push_back(part);
    if (!rest) return parts;
    text = *rest;
  }
}

// The port that a scheme has when none is written; nothing for one whose hosts are no names of the network.
std::optional<View> usual_port(View scheme) {
  if (scheme == "http" || scheme == "ws") return "80";
  if (scheme == "https" || scheme == "wss") return "443";
  if (scheme == "ftp") return "21";
  if (scheme == "file") return "";
  return std::nullopt;
}

// A number without a zero before it.
bool is_number(View n, std::size_t digits, int most) {
  if (n.empty() || n.size() > digits || !every(n, is_digit) || (n.size() > 1 && n.front() == '0')) return false;
  int value = 0;
  for (const char c : n) value = value * 10 + (c - '0');
  return value <= most;
}

bool is_user(View who) {
  const auto [user, password] = parted(who, ':');
  return !who.empty() && password != View{} && !has(user, ";=@[]^`|") && !(password && has(*password, ":;=@[]^`|"));
}

// `.` and `..` are never written: they lead elsewhere. Nor is the `C|` of a file, which is `C:`.
bool is_path(View path, bool is_file) {
  if (has(path, "^`")) return false;
  const auto parts = split(path, '/');
  for (const View part : parts | std::views::drop(1)) {
    std::string step{part};
    std::ranges::transform(step, step.begin(), [](char c) { return c == 'E' ? 'e' : c; });
    for (auto at = step.find("%2e"); at != std::string::npos; at = step.find("%2e")) step.replace(at, 3, ".");
    if (step == "." || step == "..") return false;
  }
  if (!is_file || parts.size() < 2 || parts[1].size() != 2 || parts[1][1] != '|') return true;
  return !is_small(static_cast<char>(parts[1][0] | 0x20));
}

// Eight numbers in hexadecimal, the first of the longest runs of zeros as `::`.
bool is_six(View text) {
  const auto gap = text.find("::");
  const auto read = [](View side) {
    return side.empty() ? std::vector<View>{} : split(side, ':');
  };
  std::vector<View> all = read(text.substr(0, gap));
  if (gap != View::npos) {
    const auto after = read(text.substr(gap + 2));
    while (all.size() + after.size() < 8) all.emplace_back("0");
    all.insert(all.end(), after.begin(), after.end());
  }
  const auto is_piece = [](View n) {
    return !n.empty() && n.size() <= 4 && every(n, is_hex) && (n.size() == 1 || n.front() != '0');
  };
  if (all.size() != 8 || !std::ranges::all_of(all, is_piece)) return false;
  std::size_t first = 0;
  std::size_t longest = 0;
  for (std::size_t at = 0; at < all.size(); ++at) {
    std::size_t run = 0;
    while (at + run < all.size() && all[at + run] == "0") ++run;
    if (run > longest) std::tie(first, longest) = std::pair{at, run};
  }
  std::string form;
  for (std::size_t at = 0; at < all.size(); ++at) {
    if (longest > 1 && at == first) {
      form += "::";
      at += longest - 1;
      continue;
    }
    if (!form.empty() && !form.ends_with("::")) form += ":";
    form += all[at];
  }
  return form == text;
}

bool is_host(View host, bool is_special) {
  if (host.starts_with('[')) return host.ends_with(']') && is_six(host.substr(1, host.size() - 2));
  if (host.empty() || has(host, ":@[]^|")) return false;
  if (!is_special) return true;
  // Which names outside of ASCII there are is in tables that are not here.
  const auto parts = split(host, '.');
  const auto is_foreign = [](View label) {
    return label.starts_with("xn--");
  };
  const auto is_large = [](char c) {
    return c == '%' || (c >= 'A' && c <= 'Z');
  };
  if (std::ranges::any_of(host, is_large) || std::ranges::any_of(parts, is_foreign)) return false;
  // One that ends in a number is an address of IP version 4.
  const View last = parts.back().empty() && parts.size() > 1 ? parts[parts.size() - 2] : parts.back();
  const bool is_number_at_its_end =
      (!last.empty() && every(last, is_digit)) || (last.starts_with("0x") && every(last.substr(2), is_hex));
  const auto is_byte = [](View n) {
    return is_number(n, 3, 255);
  };
  return !is_number_at_its_end || (parts.size() == 4 && std::ranges::all_of(parts, is_byte));
}

bool is_written(View text) {
  if (!every(text, [](char c) { return c >= '!' && c <= '~'; }) || has(text, "\"<>\\{}")) return false;
  const auto [before, fragment] = parted(text, '#');
  const auto [address, query] = parted(before, '?');
  const auto colon = address.find("://");
  if (colon == View::npos) return false;
  const View scheme = address.substr(0, colon);
  const View rest = address.substr(colon + 3);
  const auto usual = usual_port(scheme);
  const View both = parted(rest, '/').first;
  const View path = rest.substr(both.size());
  const auto sign = both.rfind('@');
  const bool has_user = sign != View::npos;
  const View place = has_user ? both.substr(sign + 1) : both;
  const auto end = place.starts_with('[') ? place.find(']') : place.find(':');
  const View host = end == View::npos ? place : place.substr(0, place[end] == ']' ? end + 1 : end);
  const View port = place.substr(host.size());
  // Of a file there is neither a user nor a port, and one here has no host.
  const bool is_file = scheme == "file";
  return !scheme.empty() && is_small(scheme.front()) && every(scheme, is_scheme) &&
         (!has_user || is_user(both.substr(0, sign))) && is_host(host, usual.has_value()) &&
         (port.empty() || (port.front() == ':' && is_number(port.substr(1), 5, 65'535) && port.substr(1) != usual)) &&
         !(is_file && (has_user || !port.empty() || host == "localhost")) && !(path.empty() && usual) &&
         is_path(path, is_file) && !(usual && query && has(*query, "'")) && !(fragment && has(*fragment, "`"));
}
}  // namespace

std::optional<Url> read_url(std::string_view text) {
  return is_written(text) ? std::optional{Url{Text{text}}} : std::nullopt;
}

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
