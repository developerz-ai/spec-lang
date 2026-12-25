// The `http` library's runtime for C++ (libs/http/real/cpp): what a task asks of another machine by `http.call`.
// libs/http/README.md, "How a call leaves", says it for every language.
#include "lib/http/calls/main.hpp"

#include <unistd.h>

#include <algorithm>
#include <array>
#include <charconv>
#include <chrono>
#include <format>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/file.hpp"
#include "lib/http/answer.hpp"
#include "lib/http/calls/client.hpp"
#include "lib/http/calls/hash.hpp"
#include "lib/http/wire.hpp"

namespace lib::http {

namespace {

using Headers = std::vector<std::pair<std::string, std::string>>;

constexpr std::array kMethods{"GET", "POST", "PUT", "PATCH", "DELETE"};

// The parts of a `Call`, in the order in which contract.slg has them.
struct Call {
  const rt::Text& url;
  std::string_view method;
  const rt::Text& body;
  const rt::Data& headers;
  const rt::Data& bearer;
  const rt::Data& keys;
  const rt::Data& sign;
  bool is_inside;
};

Call call_of(const rt::Data& data) {
  const auto& parts = data.values();
  return {.url = parts.at(0).text(),
          .method = kMethods.at(parts.at(1).variant()),
          .body = parts.at(2).text(),
          .headers = parts.at(3),
          .bearer = parts.at(4),
          .keys = parts.at(5),
          .sign = parts.at(6),
          .is_inside = parts.at(7).boolean()};
}

// An address, which a `Url` writes in one way.
struct Address {
  std::string_view scheme;
  std::string_view host;
  std::optional<int> port;
  // The path and the query.
  std::string_view target;
  // The scheme, the host and the port.
  std::string origin;
};

Address address_of(std::string_view url) {
  Address address;
  const std::size_t colon = url.find("://");
  address.scheme = url.substr(0, colon);
  std::string_view rest = url.substr(colon + 3);
  rest = rest.substr(0, rest.find('#'));
  const std::size_t path = std::min(rest.find_first_of("/?"), rest.size());
  address.target = rest.substr(path);
  address.host = rest.substr(0, path);
  // One with a name and a password in it does not leave, but the line that says so has its host.
  if (const std::size_t at = address.host.rfind('@'); at != std::string_view::npos) address.host.remove_prefix(at + 1);
  address.origin = std::format("{}://{}", address.scheme, address.host);
  if (const std::size_t at = address.host.rfind(':'); at != std::string_view::npos && !address.host.ends_with(']')) {
    int port = 0;
    std::from_chars(address.host.data() + at + 1, address.host.data() + address.host.size(), port);
    address.port = port;
    address.host = address.host.substr(0, at);
  }
  return address;
}

// The same each time this step of this run is asked again, and of no other step, run or store.
std::string id_of(const rt::meta::Key& key) {
  const Hash hash = sha256(rt::to_string(key.store) + "/" + key.run);
  std::string id;
  for (const unsigned char byte : std::span{hash}.first(16)) id += std::format("{:02x}", byte);
  return id;
}

// What a token may have in a header: printable ASCII, and no space at an end, which nobody would read.
bool is_sendable(std::string_view token) {
  return !token.empty() && token.front() != ' ' && token.back() != ' ' &&
         std::ranges::all_of(token, [](char c) { return c >= ' ' && c <= '~'; });
}

// What the runtime says itself, but where the program has said it. `seconds`: the time that a signature is of.
Headers said(const Call& call, const std::string& id, long long seconds, const Headers& own) {
  std::map<std::string, std::string> given;
  for (const auto& [name, value] : own) given.emplace(lower(name), value);
  Headers all{{"Connection", "close"}};
  const auto say = [&](const char* name, std::string value) {
    if (!given.contains(lower(name))) all.emplace_back(name, std::move(value));
  };
  say("User-Agent", "spec-lang");
  if (call.method != "GET") {
    if (!call.body.empty()) say("Content-Type", "text/plain; charset=utf-8");
    say("Content-Length", std::to_string(call.body.size()));
    say("Idempotency-Key", id);
  }
  if (call.bearer.is_some()) all.emplace_back("Authorization", "Bearer " + call.bearer.some().text());
  if (call.sign.is_some()) {
    const auto own_id = given.find("idempotency-key");
    const std::string name = own_id == given.end() ? id : own_id->second;
    const std::string key = from_base64(std::string_view{call.sign.some().text()}.substr(6));
    const auto made = hmac_sha256(key, std::format("{}.{}.{}", name, seconds, call.body));
    all.emplace_back("Webhook-Id", name);
    all.emplace_back("Webhook-Timestamp", std::to_string(seconds));
    all.emplace_back("Webhook-Signature", "v1," + base64({made.begin(), made.end()}));
  }
  return all;
}

Request request_of(const Call& call, const std::string& id) {
  Headers own;
  for (const auto& [name, value] : call.headers.entries()) own.emplace_back(name.text(), value.text());
  for (const auto& [name, token] : call.keys.entries()) {
    if (!is_sendable(token.text())) throw Lost{"request"};
    own.emplace_back(name.text(), token.text());
  }
  if (call.bearer.is_some() && !is_sendable(call.bearer.some().text())) throw Lost{"request"};
  const auto now = std::chrono::system_clock::now().time_since_epoch();
  Headers headers = said(call, id, std::chrono::duration_cast<std::chrono::seconds>(now).count(), own);
  headers.insert(headers.end(), own.begin(), own.end());
  const Address to = address_of(call.url);
  const bool is_secure = to.scheme == "https";
  return {.method = std::string{call.method},
          .is_secure = is_secure,
          .host = std::string{to.host},
          .port = to.port.value_or(is_secure ? 443 : 80),
          .target = std::string{to.target},
          .headers = std::move(headers),
          .body = call.body,
          .is_inside = call.is_inside};
}

// Why no reply came, for whoever runs the app. No path, no query, no header and no body: each may be a secret.
void tell(const Call& call, const rt::meta::Key& key, std::string_view why, Clock::duration took) {
  const auto at = std::chrono::floor<std::chrono::milliseconds>(std::chrono::system_clock::now());
  const std::string task = key.run.substr(0, key.run.find('/'));
  const double ms = std::chrono::duration<double, std::milli>(took).count();
  cli::write_all(
      STDERR_FILENO,
      std::format("{{\"at\":\"{:%Y-%m-%dT%H:%M:%S}Z\",\"calls\":{},\"task\":{},\"key\":{},\"why\":{},\"ms\":{:.1f}}}\n",
                  at, as_json(address_of(call.url).origin), as_json(task), as_json(id_of(key)), as_json(why), ms));
}

}  // namespace

std::optional<rt::Data> call(std::string_view name, const rt::meta::Key& key, const std::vector<rt::Data>& args) {
  const Call call = call_of(args.at(0));
  const auto began = Clock::now();
  try {
    // It is over at once and nothing leaves by it, so whoever is killed before `http.answer` has asked nobody.
    if (name == "http.send") return rt::Data{rt::Unit{}};
    // `Malformed` or `Inside`.
    if (name == "http.refuse") throw Lost{args.at(1).variant() == 1 ? "inside" : "request"};
    Reply reply = exchange(request_of(call, id_of(key)));
    return rt::Data::fields(0, {rt::Data{rt::Int{reply.status}}, rt::Data{std::move(reply.body)}});
  } catch (const Lost& lost) {
    tell(call, key, lost.why, Clock::now() - began);
    return std::nullopt;
  }
}

}  // namespace lib::http
