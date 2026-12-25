// The `http` library's runtime for C++ (libs/http/real/cpp): the reply of another machine as it stands on the wire.
#include "lib/http/calls/reply.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cstdint>
#include <optional>

namespace lib::http {

namespace {

constexpr std::string_view kLine = "\r\n";
// The size of a chunk, eight digits, and the end of its line.
constexpr std::size_t kMostSize = 10;

bool is_digit(char c) {
  return c >= '0' && c <= '9';
}
bool is_token(std::string_view text) {
  return !text.empty() && std::ranges::all_of(text, [](char c) {
    return is_digit(c) || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
           std::string_view{"!#$%&'*+-.^_`|~"}.contains(c);
  });
}
// Without what could end a line for somebody else.
bool is_line(std::string_view text) {
  return text.find_first_of(std::string_view{"\0\r\n", 3}) == std::string_view::npos;
}

// `HTTP/1.1 200 OK`; the word behind the number may be missing.
int status_of(std::string_view line) {
  const bool is_known = line.starts_with("HTTP/1.1 ") || line.starts_with("HTTP/1.0 ");
  const std::string_view rest = is_known ? line.substr(9) : "";
  const bool is_number = rest.size() >= 3 && std::ranges::all_of(rest.substr(0, 3), is_digit);
  if (!is_number || (rest.size() > 3 && rest[3] != ' ') || !is_line(rest)) throw Lost{"broken"};
  const int status = (rest[0] - '0') * 100 + (rest[1] - '0') * 10 + (rest[2] - '0');
  if (status < 100 || status > 599) throw Lost{"broken"};
  return status;
}

std::optional<std::size_t> number(std::string_view digits, int base) {
  std::size_t n = 0;
  const auto read = std::from_chars(digits.data(), digits.data() + digits.size(), n, base);
  if (digits.empty() || digits.front() == '-' || read.ptr != digits.data() + digits.size()) return std::nullopt;
  // More digits than a number has say no less that it is too large.
  return read.ec == std::errc{} ? n : SIZE_MAX;
}

// The digits of the size of a chunk. Behind them stands nothing, or a `;` and what nobody here hears.
std::string_view size_in(std::string_view line) {
  const std::size_t end = std::min(line.find_first_not_of("0123456789abcdefABCDEF"), line.size());
  std::string_view behind = line.substr(end);
  behind.remove_prefix(std::min(behind.find_first_not_of(" \t"), behind.size()));
  const bool is_said = behind.starts_with(';') && is_line(behind);
  if (end == 0 || end > 8 || (end != line.size() && !is_said)) throw Lost{"broken"};
  return line.substr(0, end);
}

bool is_utf8(std::string_view text) {
  std::size_t i = 0;
  while (i < text.size()) {
    const auto at = [&](std::size_t k) {
      return i + k < text.size() ? static_cast<unsigned char>(text[i + k]) : 0U;
    };
    const unsigned first = at(0);
    const auto goes_on = [&](std::size_t k) {
      return (at(k) & 0xC0U) == 0x80U;
    };
    if (first < 0x80) {
      i += 1;
    } else if (first >= 0xC2 && first < 0xE0 && goes_on(1)) {
      i += 2;
    } else if (first >= 0xE0 && first < 0xF0 && goes_on(1) && goes_on(2) && !(first == 0xE0 && at(1) < 0xA0) &&
               !(first == 0xED && at(1) >= 0xA0)) {
      i += 3;
    } else if (first >= 0xF0 && first < 0xF5 && goes_on(1) && goes_on(2) && goes_on(3) &&
               !(first == 0xF0 && at(1) < 0x90) && !(first == 0xF4 && at(1) >= 0x90)) {
      i += 4;
    } else {
      return false;
    }
  }
  return true;
}

}  // namespace

Reply Reader::reply(bool has_body) {
  std::size_t left = kMostHead;
  for (;;) {
    const Heard heard = head(left);
    // `100 Continue` and `103 Early Hints` say that the reply is still to come; nobody asked for 101.
    if (heard.status == 101) throw Lost{"broken"};
    if (heard.status < 200) continue;
    Reply reply{.status = heard.status, .body = ""};
    if (!has_body || heard.status == 204 || heard.status == 304) return reply;
    reply.body = body(heard);
    const bool is_plain = std::ranges::all_of(heard.headers, [](const auto& header) {
      return header.first != "content-encoding" || lower(header.second) == "identity";
    });
    if (!reply.body.empty() && (!is_plain || !is_utf8(reply.body))) throw Lost{"text"};
    return reply;
  }
}

Reader::Heard Reader::head(std::size_t& most) {
  const std::string text = up_to("\r\n\r\n", most);
  most -= text.size() + 4;
  std::string_view rest = text;
  const auto line = [&] {
    const std::size_t end = std::min(rest.find(kLine), rest.size());
    const std::string_view one = rest.substr(0, end);
    rest.remove_prefix(std::min(end + 2, rest.size()));
    return one;
  };
  Heard heard{.status = status_of(line()), .headers = {}};
  while (!rest.empty()) {
    if (heard.headers.size() == kMostHeaders) throw Lost{"size"};
    const std::string_view one = line();
    const std::size_t colon = one.find(':');
    if (colon == std::string_view::npos || !is_token(one.substr(0, colon)) || !is_line(one)) throw Lost{"broken"};
    heard.headers.emplace_back(lower(one.substr(0, colon)), trimmed(one.substr(colon + 1)));
  }
  return heard;
}

// Where it ends. What says so in two ways could be read in two ways, and is broken.
std::string Reader::body(const Heard& heard) {
  std::vector<std::string_view> sizes;
  std::vector<std::string_view> codings;
  for (const auto& [name, value] : heard.headers) {
    if (name == "content-length") sizes.push_back(value);
    if (name == "transfer-encoding") codings.push_back(value);
  }
  if (sizes.empty() && codings.empty()) {
    // Whoever stands between the two can end the connection, and not every language's TLS tells that from its own end.
    if (is_secure_) throw Lost{"broken"};
    while (read_.size() <= kMostBody && more()) continue;
    if (read_.size() > kMostBody) throw Lost{"size"};
    return std::exchange(read_, {});
  }
  if (sizes.empty() && codings.size() == 1 && lower(codings.front()) == "chunked") return chunks();
  const auto size = codings.empty() && sizes.size() == 1 ? number(sizes.front(), 10) : std::nullopt;
  if (!size) throw Lost{"broken"};
  if (*size > kMostBody) throw Lost{"size"};
  return exactly(*size);
}

std::string Reader::chunks() {
  std::string body;
  // What stands behind a size and behind the last chunk is told to nobody, and has as much room as a head, all together.
  std::size_t left = kMostHead;
  for (;;) {
    const std::string line = up_to(kLine, left + kMostSize);
    const std::string_view digits = size_in(line);
    const std::size_t size = number(digits, 16).value();
    const std::size_t beside = line.size() - digits.size();
    if (beside > left || body.size() + size > kMostBody) throw Lost{"size"};
    left -= beside;
    if (size == 0) break;
    body += exactly(size);
    if (exactly(2) != kLine) throw Lost{"broken"};
  }
  for (;;) {
    const std::string line = up_to(kLine, left);
    if (line.empty()) return body;
    left -= line.size() + 2;
  }
}

std::string Reader::up_to(std::string_view end, std::size_t most) {
  std::size_t from = 0;
  for (;;) {
    const std::size_t at = read_.find(end, from);
    if (at != std::string::npos) {
      if (at + end.size() > most) throw Lost{"size"};
      std::string taken = read_.substr(0, at);
      read_.erase(0, at + end.size());
      return taken;
    }
    if (read_.size() >= most) throw Lost{"size"};
    from = read_.size() < end.size() ? 0 : read_.size() - end.size() + 1;
    if (!more()) throw Lost{"broken"};
  }
}

std::string Reader::exactly(std::size_t size) {
  while (read_.size() < size) {
    if (!more()) throw Lost{"broken"};
  }
  std::string taken = read_.substr(0, size);
  read_.erase(0, size);
  return taken;
}

bool Reader::more() {
  std::array<char, kMostHead> some{};
  const std::size_t n = channel_.read(some, until_);
  read_.append(some.data(), n);
  return n > 0;
}

}  // namespace lib::http
