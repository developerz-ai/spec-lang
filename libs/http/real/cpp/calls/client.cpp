// The `http` library's runtime for C++ (libs/http/real/cpp): one request to another machine and its reply. libcurl makes the
// connection: the address, the proxy, TLS, and the certificates that this system trusts. What is said on it is ours, the
// same bytes as in every language.
#include "lib/http/calls/client.hpp"

#include <arpa/inet.h>
#include <curl/curl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <sys/socket.h>

#include <algorithm>
#include <array>
#include <cerrno>
#include <charconv>
#include <chrono>
#include <csignal>
#include <cstdlib>
#include <future>
#include <memory>
#include <mutex>
#include <optional>

#include "lib/cli/waits/threads.hpp"
#include "lib/http/calls/address.hpp"
#include "lib/http/calls/hash.hpp"
#include "lib/http/calls/reply.hpp"

namespace lib::http {

namespace {

constexpr std::chrono::seconds kConnect{10};
constexpr std::chrono::seconds kWhole{60};

// libcurl would write the keys of each connection where this variable says. It is gone before there is a second thread that
// reads the environment.
[[maybe_unused]] const int kNoKeys = ::unsetenv("SSLKEYLOGFILE");

std::string env(const char* name) {
  const char* value = std::getenv(name);
  return value == nullptr ? "" : value;
}

std::string bare(std::string_view host) {
  if (host.starts_with('[') && host.ends_with(']')) host = host.substr(1, host.size() - 2);
  return std::string{host};
}

// A `Url` writes four numbers for an IPv4 address, and no name has a colon.
bool is_address(const std::string& host) {
  in_addr four{};
  return host.contains(':') || ::inet_pton(AF_INET, host.c_str(), &four) == 1;
}

// ---- a proxy ----

struct Proxy {
  std::string host;
  int port = 80;
  // What it is told of who asks: `Basic ..`, from the name and password in its address.
  std::string authorization;
};

std::string without_percents(std::string_view text) {
  std::string plain;
  for (std::size_t i = 0; i < text.size(); ++i) {
    unsigned byte = 0;
    const char* at = text.data() + i;
    if (*at == '%' && i + 2 < text.size() && std::from_chars(at + 1, at + 3, byte, 16).ptr == at + 3) {
      plain += static_cast<char>(byte);
      i += 2;
    } else {
      plain += *at;
    }
  }
  return plain;
}

bool is_left_out(const std::string& host, std::string_view list) {
  while (!list.empty()) {
    const std::size_t end = std::min(list.find(','), list.size());
    std::string part = lower(trimmed(list.substr(0, end)));
    list.remove_prefix(std::min(end + 1, list.size()));
    if (part.starts_with('.')) part.erase(0, 1);
    if (part == "*" || (!part.empty() && (host == part || host.ends_with("." + part)))) return true;
  }
  return false;
}

// The proxy that the environment names for this request, if it names one.
std::optional<Proxy> proxy_of(const Request& request) {
  // A server that is started for each request has a header `Proxy` as HTTP_PROXY: only the small one counts.
  std::string said = env(request.is_secure ? "https_proxy" : "http_proxy");
  if (said.empty() && request.is_secure) said = env("HTTPS_PROXY");
  if (said.empty()) return std::nullopt;
  const std::string left_out = env("no_proxy").empty() ? env("NO_PROXY") : env("no_proxy");
  if (is_left_out(lower(request.host), left_out)) return std::nullopt;
  std::string_view rest = said;
  if (const std::size_t scheme = rest.find("://"); scheme != std::string_view::npos) {
    if (lower(rest.substr(0, scheme)) != "http") throw Lost{"proxy"};
    rest.remove_prefix(scheme + 3);
  }
  rest = rest.substr(0, rest.find_first_of("/?#"));
  Proxy proxy;
  if (const std::size_t at = rest.rfind('@'); at != std::string_view::npos) {
    const std::string_view user = rest.substr(0, at);
    const std::size_t colon = std::min(user.find(':'), user.size());
    const std::string password = without_percents(user.substr(std::min(colon + 1, user.size())));
    proxy.authorization = "Basic " + base64(without_percents(user.substr(0, colon)) + ":" + password);
    rest.remove_prefix(at + 1);
  }
  const std::size_t bracket = rest.starts_with('[') ? rest.find(']') : 0;
  if (const std::size_t colon = rest.find(':', std::min(bracket, rest.size())); colon != std::string_view::npos) {
    const std::string_view digits = rest.substr(colon + 1);
    const auto read = std::from_chars(digits.data(), digits.data() + digits.size(), proxy.port);
    if (read.ec != std::errc{} || read.ptr != digits.data() + digits.size()) throw Lost{"proxy"};
    rest = rest.substr(0, colon);
  }
  if (rest.empty() || proxy.port < 0 || proxy.port > 65'535) throw Lost{"proxy"};
  proxy.host = rest;
  return proxy;
}

// ---- a connection ----

// Waits until the socket is ready for one of `events`; false when the time is over first.
bool is_ready(curl_socket_t socket, short events, Clock::time_point until) {
  for (;;) {
    const auto left = std::chrono::ceil<std::chrono::milliseconds>(until - Clock::now()).count();
    if (left <= 0) return false;
    pollfd one{.fd = socket, .events = events, .revents = 0};
    const int ready = ::poll(&one, 1, static_cast<int>(left));
    if (ready > 0) return true;
    if (ready < 0 && errno != EINTR) return false;
  }
}

struct Free {
  void operator()(CURL* handle) const {
    ::curl_easy_cleanup(handle);
  }
  void operator()(curl_slist* list) const {
    ::curl_slist_free_all(list);
  }
};
using List = std::unique_ptr<curl_slist, Free>;

List list_of(const std::vector<std::string>& lines) {
  List list;
  for (const std::string& line : lines) {
    curl_slist* longer = ::curl_slist_append(list.get(), line.c_str());
    if (longer == nullptr) throw std::bad_alloc{};
    [[maybe_unused]] const curl_slist* old = list.release();
    list.reset(longer);
  }
  return list;
}

// A connection that libcurl has made.
class Connection : public Channel {
 public:
  // `addresses`: of the host, or of the proxy where a request goes to one as it is.
  Connection(const Request& request, const std::optional<Proxy>& proxy, const std::vector<std::string>& addresses,
             Clock::time_point until) {
    static std::once_flag once;
    std::call_once(once, [] { ::curl_global_init(CURL_GLOBAL_DEFAULT); });
    handle_.reset(::curl_easy_init());
    if (!handle_) throw std::bad_alloc{};
    const bool is_tunnel = proxy && request.is_secure;
    const std::string& host = proxy && !is_tunnel ? proxy->host : request.host;
    const int port = proxy && !is_tunnel ? proxy->port : request.port;
    const std::string at = host + ":" + std::to_string(port);
    set(CURLOPT_URL, ((request.is_secure ? "https://" : "http://") + at + "/").c_str());
    set(CURLOPT_PROTOCOLS_STR, "http,https");
    set(CURLOPT_CONNECT_ONLY, 1L);
    set(CURLOPT_NOSIGNAL, 1L);
    set(CURLOPT_HTTP_VERSION, static_cast<long>(CURL_HTTP_VERSION_1_1));
    set(CURLOPT_SSLVERSION, static_cast<long>(CURL_SSLVERSION_TLSv1_2));
    const auto left = std::chrono::ceil<std::chrono::milliseconds>(until - Clock::now()).count();
    set(CURLOPT_CONNECTTIMEOUT_MS, std::max(1L, static_cast<long>(left)));
    // It goes to what was asked about, wherever the name leads a moment later.
    List pinned;
    if (!addresses.empty() && !is_address(bare(host))) {
      std::string line = at + ":";
      for (const std::string& one : addresses) line += (line.ends_with(':') ? "" : ",") + bracketed(one);
      pinned = list_of({line});
      set(CURLOPT_RESOLVE, pinned.get());
    }
    // It reads the environment too, and otherwise than libs/http/README.md says.
    const std::string by = is_tunnel ? "http://" + proxy->host + ":" + std::to_string(proxy->port) : "";
    set(CURLOPT_PROXY, by.c_str());
    set(CURLOPT_NOPROXY, "");
    const List said =
        list_of({"User-Agent:", "Proxy-Connection:", "Proxy-Authorization: " + (proxy ? proxy->authorization : "")});
    if (is_tunnel) {
      set(CURLOPT_HTTPPROXYTUNNEL, 1L);
      set(CURLOPT_HEADEROPT, static_cast<long>(CURLHEADER_SEPARATE));
      set(CURLOPT_PROXYHEADER, said.get());
    }
    if (const std::string roots = env("SSL_CERT_FILE"); !roots.empty()) {
      set(CURLOPT_CAINFO, roots.c_str());
      set(CURLOPT_CAPATH, static_cast<const char*>(nullptr));
    }
    const CURLcode done = ::curl_easy_perform(handle_.get());
    if (done != CURLE_OK) throw Lost{why_of(done, proxy.has_value(), is_tunnel)};
    if (::curl_easy_getinfo(handle_.get(), CURLINFO_ACTIVESOCKET, &socket_) != CURLE_OK) throw Lost{"connect"};
  }

  std::size_t read(std::span<char> into, Clock::time_point until) override {
    for (;;) {
      std::size_t n = 0;
      const CURLcode done = ::curl_easy_recv(handle_.get(), into.data(), into.size(), &n);
      if (done == CURLE_OK) return n;
      // Many end TLS without the end that it has. What came before is whole by its own length, or is broken.
      if (done != CURLE_AGAIN) return 0;
      if (!is_ready(socket_, POLLIN, until)) throw Lost{"time"};
    }
  }
  void write(std::string_view bytes, Clock::time_point until) override {
    while (!bytes.empty()) {
      std::size_t n = 0;
      const CURLcode done = ::curl_easy_send(handle_.get(), bytes.data(), bytes.size(), &n);
      if (done == CURLE_AGAIN) {
        if (!is_ready(socket_, POLLOUT, until)) throw Lost{"time"};
      } else if (done != CURLE_OK) {
        // Who takes no more may have said why.
        return;
      }
      bytes.remove_prefix(n);
    }
  }

 private:
  static std::string bracketed(const std::string& address) {
    return address.contains(':') ? "[" + address + "]" : address;
  }

  template <class T>
  void set(CURLoption option, T value) {
    if (::curl_easy_setopt(handle_.get(), option, value) != CURLE_OK) throw Lost{"connect"};
  }

  [[nodiscard]] std::string_view why_of(CURLcode done, bool has_proxy, bool is_tunnel) const {
    long answered = 0;
    if (is_tunnel) ::curl_easy_getinfo(handle_.get(), CURLINFO_HTTP_CONNECTCODE, &answered);
    const bool is_through = !has_proxy || (answered >= 200 && answered < 300);
    if (!is_through) return "proxy";
    switch (done) {
      case CURLE_PEER_FAILED_VERIFICATION:
      case CURLE_SSL_CACERT_BADFILE:
      case CURLE_SSL_ISSUER_ERROR:
        return "certificate";
      default:
        return "connect";
    }
  }

  std::unique_ptr<CURL, Free> handle_;
  curl_socket_t socket_ = CURL_SOCKET_BAD;
};

// The addresses of a name, asked on a thread of its own: a resolver takes longer than a call may.
std::vector<std::string> addresses_of(const std::string& host, const Resolve& resolve, Clock::time_point until) {
  auto answer = std::make_shared<std::promise<std::vector<std::string>>>();
  auto found = answer->get_future();
  cli::waits::start_thread([answer, host, resolve] {
    try {
      answer->set_value(resolve(host));
    } catch (...) {
      answer->set_exception(std::current_exception());
    }
  });
  if (found.wait_until(until) != std::future_status::ready) return {};
  return found.get();
}

std::unique_ptr<Channel> connection_of(const Request& request, const std::optional<Proxy>& proxy,
                                       const Resolve& resolve, Clock::time_point until) {
  std::vector<std::string> addresses;
  // Behind a proxy the names are its to look up.
  if (!proxy) {
    const std::string host = bare(request.host);
    addresses = is_address(host) ? std::vector{host} : addresses_of(host, resolve, until);
    if (addresses.empty()) throw Lost{"address"};
    if (!request.is_inside && !std::ranges::all_of(addresses, is_public)) throw Lost{"inside"};
  }
  return std::make_unique<Connection>(request, proxy, addresses, until);
}

// The bytes of a request. To a proxy that passes it on, its first line has the whole address.
std::string written(const Request& request, const std::optional<Proxy>& proxy) {
  const bool is_usual = request.port == (request.is_secure ? 443 : 80);
  const std::string at = is_usual ? request.host : request.host + ":" + std::to_string(request.port);
  const bool is_passed_on = proxy && !request.is_secure;
  std::string bytes = request.method + " " + (is_passed_on ? "http://" + at : "") + request.target + " HTTP/1.1\r\n";
  bytes += "Host: " + at + "\r\n";
  if (is_passed_on && !proxy->authorization.empty()) bytes += "Proxy-Authorization: " + proxy->authorization + "\r\n";
  for (const auto& [name, value] : request.headers) bytes.append(name).append(": ").append(value).append("\r\n");
  return bytes + "\r\n" + request.body;
}

}  // namespace

std::vector<std::string> by_system(const std::string& host) {
  addrinfo wanted{};
  wanted.ai_socktype = SOCK_STREAM;
  addrinfo* found = nullptr;
  if (::getaddrinfo(host.c_str(), nullptr, &wanted, &found) != 0) return {};
  const std::unique_ptr<addrinfo, decltype(&::freeaddrinfo)> kept{found, &::freeaddrinfo};
  std::vector<std::string> all;
  for (const addrinfo* one = found; one != nullptr; one = one->ai_next) {
    std::array<char, NI_MAXHOST> text{};
    if (::getnameinfo(one->ai_addr, one->ai_addrlen, text.data(), text.size(), nullptr, 0, NI_NUMERICHOST) != 0)
      continue;
    if (std::ranges::find(all, std::string_view{text.data()}) == all.end()) all.emplace_back(text.data());
  }
  return all;
}

Reply exchange(const Request& request, const Resolve& resolve) {
  // To write to a connection that is over is no reason to end.
  sigset_t pipe;
  sigemptyset(&pipe);
  sigaddset(&pipe, SIGPIPE);
  ::pthread_sigmask(SIG_BLOCK, &pipe, nullptr);
  const auto began = Clock::now();
  const auto proxy = proxy_of(request);
  const auto channel = connection_of(request, proxy, resolve, began + kConnect);
  channel->write(written(request, proxy), began + kWhole);
  return Reader{*channel, request.is_secure, began + kWhole}.reply(true);
}

}  // namespace lib::http
