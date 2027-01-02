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
#include <set>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/file.hpp"
#include "lib/http/answer.hpp"
#include "lib/http/calls/address.hpp"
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
  // What stands between the scheme and the path, a name and a password too.
  std::string_view all;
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
  address.all = address.host = rest.substr(0, path);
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

// What a value may have: nothing, or printable ASCII with tabs and spaces inside it.
bool is_value(std::string_view value) {
  const auto is_blank = [](char c) {
    return c == ' ' || c == '\t';
  };
  return value.empty() || (!is_blank(value.front()) && !is_blank(value.back()) &&
                           std::ranges::all_of(value, [](char c) { return c == '\t' || (c >= ' ' && c <= '~'); }));
}

// What stands here, or says who asks, or would change where the request ends: no name that a program gives.
constexpr std::array<std::string_view, 13> kOwn{
    "host",    "connection", "content-length",      "transfer-encoding", "accept-encoding",   "expect",           "te",
    "trailer", "upgrade",    "proxy-authorization", "webhook-id",        "webhook-timestamp", "webhook-signature"};

// Of a name in small letters.
bool is_name(std::string_view name) {
  const auto is_sign = [](char c) {
    return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ||
           std::string_view{"!#$%&'*+.^_`|~-"}.find(c) != std::string_view::npos;
  };
  return !name.empty() && std::ranges::all_of(name, is_sign) && std::ranges::find(kOwn, name) == kOwn.end();
}

// What `permit` of libs/http/contract.slg asks of all but the host, once more where a request leaves: whoever comes here by
// another way writes no header line of their own and sends no secret in the clear. scripts/strangers/requests.ts asks both
// the same.
bool may_leave(const Call& call) {
  const Address to = address_of(call.url);
  const bool is_plain = to.scheme == "http";
  std::set<std::string> names;
  const auto is_new = [&names](const rt::Data& name) {
    const std::string small = lower(name.text());
    return is_name(small) && names.insert(small).second;
  };
  // These carry a secret, so they come from `bearer` and `keys`.
  const auto is_open = [&](const auto& header) {
    const std::string small = lower(header.first.text());
    return is_new(header.first) && small != "authorization" && small != "cookie" && is_value(header.second.text());
  };
  const auto is_key = [&](const auto& key) {
    return is_new(key.first) && is_sendable(key.second.text());
  };
  const bool has_secret = call.bearer.is_some() || !call.keys.entries().empty();
  return (is_plain || to.scheme == "https") && to.all.find('@') == std::string_view::npos &&
         (call.method != "GET" || call.body.empty()) && std::ranges::all_of(call.headers.entries(), is_open) &&
         std::ranges::all_of(call.keys.entries(), is_key) &&
         (!call.bearer.is_some() || is_sendable(call.bearer.some().text())) &&
         (!is_plain || call.is_inside || !has_secret);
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
  if (!may_leave(call)) throw Lost{"request"};
  const Address to = address_of(call.url);
  // Before a name is looked up, and before a proxy is asked, who looks it up itself.
  if (!call.is_inside && !is_public_host(to.host)) throw Lost{"inside"};
  Headers own;
  for (const auto& [name, value] : call.headers.entries()) own.emplace_back(name.text(), value.text());
  for (const auto& [name, token] : call.keys.entries()) own.emplace_back(name.text(), token.text());
  const auto now = std::chrono::system_clock::now().time_since_epoch();
  Headers headers = said(call, id, std::chrono::duration_cast<std::chrono::seconds>(now).count(), own);
  headers.insert(headers.end(), own.begin(), own.end());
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
  // What `http.refuse` gets nobody has permitted.
  const Call call = call_of(name == "http.refuse" ? args.at(0) : args.at(0).values().at(0));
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
