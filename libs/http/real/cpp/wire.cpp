// The `http` library's runtime for C++ (libs/http/real/cpp): HTTP/1.1 as it stands on the wire.
#include "lib/http/wire.hpp"

#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cerrno>
#include <charconv>
#include <format>

namespace lib::http {

namespace {

// The most of a refused request that is read before the connection ends, so that its sender comes to the answer.
constexpr std::size_t kMostLeft = 4 * kMostBody;

constexpr std::array<std::string_view, 9> kMethods{"GET",    "HEAD",    "POST",  "PUT",    "PATCH",
                                                   "DELETE", "OPTIONS", "TRACE", "CONNECT"};

bool is_digit(char c) {
  return c >= '0' && c <= '9';
}
bool is_letter(char c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}
bool is_graphic(char c) {
  return c > 0x20 && c < 0x7f;
}
bool is_one_of(char c, std::string_view others) {
  return is_letter(c) || is_digit(c) || others.contains(c);
}
bool is_token(std::string_view text) {
  return !text.empty() && std::ranges::all_of(text, [](char c) { return is_one_of(c, "!#$%&'*+-.^_`|~"); });
}

std::vector<std::string_view> split(std::string_view text, char at) {
  std::vector<std::string_view> all;
  for (;;) {
    const std::size_t end = text.find(at);
    all.push_back(text.substr(0, end));
    if (end == std::string_view::npos) return all;
    text.remove_prefix(end + 1);
  }
}

// The path and what follows it. Whoever takes this server for a proxy says the whole address.
std::string own_target(std::string_view target) {
  for (const std::string_view scheme : {"http://", "https://"}) {
    if (!target.starts_with(scheme)) continue;
    const std::string_view rest = target.substr(scheme.size());
    const std::size_t path = std::min(rest.find_first_of("/?#"), rest.size());
    const std::string_view own = rest.substr(path);
    return own.starts_with('/') ? std::string{own} : "/" + std::string{own};
  }
  if (!target.starts_with('/') && target != "*") throw Bad{400};
  return std::string{target};
}

// `GET /orders?status=Open HTTP/1.1`; whether it is 1.1, and not 1.0.
bool read_line(std::string_view line, Head& head) {
  const auto words = split(line, ' ');
  if (words.size() != 3) throw Bad{400};
  const std::string_view method = words[0];
  const std::string_view target = words[1];
  const std::string_view version = words[2];
  const auto is_shown = [](std::string_view word) {
    return !word.empty() && std::ranges::all_of(word, is_graphic);
  };
  if (!is_token(method) || !is_shown(target) || !is_shown(version) || !version.starts_with("HTTP/")) throw Bad{400};
  if (version != "HTTP/1.1" && version != "HTTP/1.0") throw Bad{505};
  if (std::ranges::find(kMethods, method) == kMethods.end()) throw Bad{501};
  head.method = method;
  head.target = own_target(target);
  return version == "HTTP/1.1";
}

// `Name: value`, without a space before the colon and none at the start of the line, where an old rule had it go on.
std::pair<std::string, std::string> read_header(std::string_view line) {
  const std::size_t colon = line.find(':');
  if (colon == std::string_view::npos || !is_token(line.substr(0, colon))) throw Bad{400};
  return {lower(line.substr(0, colon)), std::string{trimmed(line.substr(colon + 1))}};
}

std::vector<std::string_view> all_of(const Head& head, std::string_view name) {
  std::vector<std::string_view> all;
  for (const auto& [own, value] : head.headers) {
    if (own == name) all.push_back(value);
  }
  return all;
}

void expect_host(const Head& head, bool is_new) {
  const auto hosts = all_of(head, "host");
  if (hosts.empty() && !is_new) return;
  const auto fits = [](char c) {
    return is_one_of(c, "-._~%!$&'()*+,;=:[]");
  };
  if (hosts.size() != 1 || !std::ranges::all_of(hosts.front(), fits)) throw Bad{400};
}

// One length or one way to tell the end, never both and never two.
std::optional<std::size_t> length_of(const Head& head, bool is_new) {
  const auto lengths = all_of(head, "content-length");
  const auto codings = all_of(head, "transfer-encoding");
  if (lengths.empty() && codings.empty()) return 0;
  if (codings.size() == 1 && lengths.empty() && is_new && lower(codings.front()) == "chunked") return std::nullopt;
  if (lengths.size() != 1 || !codings.empty()) throw Bad{400};
  const std::string_view digits = lengths.front();
  if (digits.empty() || !std::ranges::all_of(digits, is_digit)) throw Bad{400};
  std::size_t length = 0;
  // More digits than a length has say no less that it is too long.
  const auto read = std::from_chars(digits.data(), digits.data() + digits.size(), length);
  if (read.ec != std::errc{} || length > kMostBody) throw Bad{413};
  return length;
}

std::string_view reason(int status) {
  switch (status) {
    case 200:
      return "OK";
    case 204:
      return "No Content";
    case 400:
      return "Bad Request";
    case 401:
      return "Unauthorized";
    case 402:
      return "Payment Required";
    case 403:
      return "Forbidden";
    case 404:
      return "Not Found";
    case 405:
      return "Method Not Allowed";
    case 409:
      return "Conflict";
    case 410:
      return "Gone";
    case 413:
      return "Content Too Large";
    case 415:
      return "Unsupported Media Type";
    case 422:
      return "Unprocessable Content";
    case 429:
      return "Too Many Requests";
    case 431:
      return "Request Header Fields Too Large";
    case 500:
      return "Internal Server Error";
    case 501:
      return "Not Implemented";
    case 503:
      return "Service Unavailable";
    case 505:
      return "HTTP Version Not Supported";
    case 507:
      return "Insufficient Storage";
    default:
      // The number says it.
      return "Refused";
  }
}

int hex(char c) {
  if (is_digit(c)) return c - '0';
  if (c >= 'a' && c <= 'f') return c - 'a' + 10;
  if (c >= 'A' && c <= 'F') return c - 'A' + 10;
  return -1;
}

}  // namespace

std::optional<std::string> Head::header(std::string_view name) const {
  std::optional<std::string> joined;
  for (const std::string_view value : all_of(*this, name)) {
    joined = joined ? *joined + ", " + std::string{value} : std::string{value};
  }
  return joined;
}

std::string lower(std::string_view text) {
  std::string out{text};
  std::ranges::transform(out, out.begin(), [](char c) { return c >= 'A' && c <= 'Z' ? static_cast<char>(c + 32) : c; });
  return out;
}

std::string_view trimmed(std::string_view text) {
  const std::size_t from = std::min(text.find_first_not_of(" \t"), text.size());
  text.remove_prefix(from);
  return text.substr(0, text.find_last_not_of(" \t") + 1);
}

std::optional<std::pair<Head, std::size_t>> read_head(std::string_view bytes) {
  // An empty line before a request is what some clients leave behind the last one.
  const std::size_t start = bytes.starts_with("\r\n") ? 2 : 0;
  const std::size_t end = bytes.substr(start, kMostHead + 3).find("\r\n\r\n");
  if (end == std::string_view::npos) {
    if (bytes.size() - start >= kMostHead) throw Bad{431};
    return std::nullopt;
  }
  auto lines = split(bytes.substr(start, end), '\n');
  for (std::size_t i = 0; i < lines.size(); ++i) {
    // The last line has lost its end to the empty one.
    if (i + 1 < lines.size()) {
      if (!lines[i].ends_with('\r')) throw Bad{400};
      lines[i].remove_suffix(1);
    }
    const auto is_control = [](char c) {
      return (static_cast<unsigned char>(c) < 0x20 && c != '\t') || c == 0x7f;
    };
    if (std::ranges::any_of(lines[i], is_control)) throw Bad{400};
  }
  Head head;
  const bool is_new = read_line(lines.front(), head);
  if (lines.size() - 1 > kMostHeaders) throw Bad{431};
  for (std::size_t i = 1; i < lines.size(); ++i) head.headers.push_back(read_header(lines[i]));
  expect_host(head, is_new);
  head.length = length_of(head, is_new);
  const std::string connection = lower(head.header("connection").value_or(""));
  const auto closes = [](std::string_view word) {
    return trimmed(word) == "close";
  };
  head.goes_on = is_new && std::ranges::none_of(split(connection, ','), closes);
  return std::pair{std::move(head), start + end + 4};
}

bool Chunks::take(std::string& bytes) {
  std::string_view rest = bytes;
  const auto taken = [&](bool is_over) {
    bytes.erase(0, bytes.size() - rest.size());
    return is_over;
  };
  for (;;) {
    if (next_ == Next::Bytes) {
      const std::string_view some = rest.substr(0, left_);
      body += some;
      rest.remove_prefix(some.size());
      left_ -= some.size();
      if (left_ > 0) return taken(false);
      next_ = Next::End;
    }
    if (next_ == Next::End) {
      if (rest.empty() || rest == "\r") return taken(false);
      if (!rest.starts_with("\r\n")) throw Bad{400};
      rest.remove_prefix(2);
      next_ = Next::Size;
      if (is_last_) return taken(true);
    }
    // Eight digits are more than any chunk may have.
    const std::string_view line = rest.substr(0, 10);
    std::size_t size = 0;
    std::size_t digits = 0;
    while (digits < line.size() && hex(line[digits]) >= 0)
      size = size * 16 + static_cast<std::size_t>(hex(line[digits++]));
    const std::string_view behind = line.substr(digits);
    if (line.size() < 10 && (behind.empty() || (behind == "\r" && digits > 0))) return taken(false);
    // What may stand behind a size says nothing that anybody here would hear.
    if (digits == 0 || !behind.starts_with("\r\n")) throw Bad{400};
    if (size > kMostBody - body.size()) throw Bad{413};
    rest.remove_prefix(digits + 2);
    left_ = size;
    is_last_ = size == 0;
    next_ = is_last_ ? Next::End : Next::Bytes;
  }
}

std::string written(const Answer& answer, bool is_head, bool is_last) {
  const auto now = std::chrono::floor<std::chrono::seconds>(std::chrono::system_clock::now());
  std::string out = std::format("HTTP/1.1 {} {}\r\nDate: {:%a, %d %b %Y %H:%M:%S} GMT\r\n", answer.status,
                                reason(answer.status), now);
  if (answer.body) {
    out += std::format("Content-Type: application/json\r\nContent-Length: {}\r\n", answer.body->size());
  } else if (answer.status != 204) {
    out += "Content-Length: 0\r\n";
  }
  out += "Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n";
  for (const auto& [name, value] : answer.headers) out += name + ": " + value + "\r\n";
  if (is_last) out += "Connection: close\r\n";
  out += "\r\n";
  if (answer.body && !is_head) out += *answer.body;
  return out;
}

Wire::Wire(cli::UniqueFd socket) : socket_(std::move(socket)) {
  const int on = 1;
  const struct timeval patience{.tv_sec = kPatience.count(), .tv_usec = 0};
  if (::setsockopt(socket_.get(), IPPROTO_TCP, TCP_NODELAY, &on, sizeof on) != 0 ||
      ::setsockopt(socket_.get(), SOL_SOCKET, SO_SNDTIMEO, &patience, sizeof patience) != 0) {
    throw Gone{};
  }
}

void Wire::more(Clock::time_point end) {
  for (;;) {
    const auto left = std::chrono::ceil<std::chrono::milliseconds>(end - Clock::now()).count();
    struct pollfd readable{.fd = socket_.get(), .events = POLLIN, .revents = 0};
    const int came = left <= 0 ? 0 : ::poll(&readable, 1, static_cast<int>(left));
    if (came == 0) throw Gone{};
    std::array<char, 16 * std::size_t{1024}> bytes;
    const ssize_t n = came < 0 ? -1 : ::recv(socket_.get(), bytes.data(), bytes.size(), 0);
    if (n > 0) {
      read_.append(bytes.data(), static_cast<std::size_t>(n));
      return;
    }
    if (n == 0 || errno != EINTR) throw Gone{};
  }
}

Head Wire::head(Clock::time_point end) {
  for (;;) {
    if (auto found = read_head(read_)) {
      read_.erase(0, found->second);
      return std::move(found->first);
    }
    more(end);
  }
}

std::string Wire::body(const Head& head, Clock::time_point end) {
  if (read_.empty() && lower(head.header("expect").value_or("")) == "100-continue") {
    write("HTTP/1.1 100 Continue\r\n\r\n");
  }
  // It is held until its call is made, with those of everybody else: so it has the room that it needs, and once.
  if (!head.length) {
    Chunks chunks;
    while (!chunks.take(read_)) more(end);
    chunks.body.shrink_to_fit();
    return std::move(chunks.body);
  }
  std::string body;
  body.reserve(*head.length);
  for (;;) {
    const std::size_t some = std::min(read_.size(), *head.length - body.size());
    body.append(read_, 0, some);
    read_.erase(0, some);
    if (body.size() == *head.length) return body;
    more(end);
  }
}

void Wire::write(std::string_view bytes) {
  while (!bytes.empty()) {
    const ssize_t n = ::send(socket_.get(), bytes.data(), bytes.size(), 0);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) throw Gone{};
    bytes.remove_prefix(static_cast<std::size_t>(n));
  }
}

void Wire::end() {
  const auto end = Clock::now() + std::chrono::seconds{1};
  if (::shutdown(socket_.get(), SHUT_WR) != 0) return;
  try {
    for (std::size_t heard = 0; heard < kMostLeft; heard += read_.size()) {
      read_.clear();
      more(end);
    }
  } catch (const Gone&) {
    // Nothing more comes.
    return;
  }
}

}  // namespace lib::http
