// The `http` library's runtime for C++ (libs/http/real/cpp): the server.
#include "lib/http/serve.hpp"

#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cerrno>
#include <condition_variable>
#include <cstring>
#include <deque>
#include <exception>
#include <memory>
#include <mutex>
#include <system_error>
#include <thread>
#include <utility>

#include "lib/cli/waits/main.hpp"
#include "lib/cli/waits/signals.hpp"
#include "lib/cli/waits/threads.hpp"
#include "lib/http/desk.hpp"
#include "lib/http/log.hpp"

namespace lib::http {

namespace {

using cli::waits::Ended;
using std::chrono::milliseconds;

constexpr std::string_view kHost = "127.0.0.1";
constexpr std::string_view kPort = "8080";

// Each connection has a thread.
constexpr std::size_t kMostAtOnce = 1024;
// While the last answers go out it looks so often whether they have.
constexpr milliseconds kClosing{10};

// The requests that have become calls, on their way to the thread that has the world.
class Inbox {
 public:
  void put(std::unique_ptr<Asking> asking) {
    const std::scoped_lock lock{mutex_};
    askings_.push_back(std::move(asking));
    came_.notify_one();
  }
  // Whoever waits looks up.
  void wake() {
    const std::scoped_lock lock{mutex_};
    is_woken_ = true;
    came_.notify_one();
  }
  // Until something is there, so long at most.
  void wait(milliseconds time) {
    std::unique_lock lock{mutex_};
    came_.wait_for(lock, time, [&] { return is_woken_ || !askings_.empty(); });
    is_woken_ = false;
  }
  // The first that is there, or null.
  std::unique_ptr<Asking> take() {
    const std::scoped_lock lock{mutex_};
    if (askings_.empty()) return nullptr;
    auto first = std::move(askings_.front());
    askings_.pop_front();
    return first;
  }

 private:
  std::mutex mutex_;
  std::condition_variable came_;
  std::deque<std::unique_ptr<Asking>> askings_;
  bool is_woken_ = false;
};

// What every connection has a hand on.
struct Shared {
  explicit Shared(const rt::meta::App& manifest) : routes(manifest), app(manifest) {}

  Routes routes;
  const rt::meta::App& app;
  Inbox inbox;
  std::atomic<std::size_t> connections = 0;
  // The requests that are read and not answered.
  std::atomic<std::size_t> open = 0;
  std::atomic<bool> is_closing = false;
};

// One more, until it is gone.
class Counted {
 public:
  explicit Counted(std::atomic<std::size_t>& count) : count_(count) {
    ++count_;
  }
  ~Counted() {
    --count_;
  }
  Counted(const Counted&) = delete;
  Counted& operator=(const Counted&) = delete;

 private:
  std::atomic<std::size_t>& count_;
};

// Where it listens.
struct At {
  std::string host;
  std::string port;
};

At place(const std::vector<std::string_view>& args) {
  std::optional<std::string> host;
  std::optional<std::string> port;
  const auto usage = [](const std::string& message) {
    return Ended{cli::failure(message, cli::kUsage)};
  };
  for (std::size_t i = 0; i < args.size(); i += 2) {
    const std::string flag{args[i]};
    if (flag != "--host" && flag != "--port") throw usage("unexpected argument \"" + flag + "\"");
    if (i + 1 == args.size()) throw usage(flag + " needs a value");
    auto& said = flag == "--host" ? host : port;
    if (said) throw usage(flag + " given twice");
    said = std::string{args[i + 1]};
  }
  const At at{host.value_or(std::string{kHost}), port.value_or(std::string{kPort})};
  const bool is_number =
      !at.port.empty() && at.port.size() <= 5 && at.port.find_first_not_of("0123456789") == std::string::npos;
  if (!is_number || std::stoi(at.port) > 65'535) throw usage("--port: not a port");
  return at;
}

// The name of an error of the system that a user can do something about.
std::string code(int error) {
  switch (error) {
    case EADDRINUSE:
      return "EADDRINUSE";
    case EADDRNOTAVAIL:
      return "EADDRNOTAVAIL";
    case EACCES:
      return "EACCES";
    default:
      return std::strerror(error);
  }
}

// A socket that no other program gets which this one may start. macOS cannot say that as it opens one.
cli::UniqueFd kept(int fd) {
  if (fd >= 0) ::fcntl(fd, F_SETFD, FD_CLOEXEC);
  return cli::UniqueFd{fd};
}

cli::UniqueFd listen_at(const At& at) {
  const auto refused = [&](const std::string& why) {
    return Ended{cli::failure("cannot listen on " + at.host + ":" + at.port + ": " + why, cli::kRefused)};
  };
  struct addrinfo asked{};
  asked.ai_socktype = SOCK_STREAM;
  asked.ai_flags = AI_NUMERICSERV | AI_PASSIVE;
  struct addrinfo* found = nullptr;
  if (const int error = ::getaddrinfo(at.host.c_str(), at.port.c_str(), &asked, &found); error != 0) {
    throw refused(::gai_strerror(error));
  }
  const std::unique_ptr<struct addrinfo, decltype(&::freeaddrinfo)> all{found, &::freeaddrinfo};
  int error = EADDRNOTAVAIL;
  for (const auto* one = found; one != nullptr; one = one->ai_next) {
    cli::UniqueFd listener = kept(::socket(one->ai_family, one->ai_socktype, one->ai_protocol));
    const int on = 1;
    if (listener && ::setsockopt(listener.get(), SOL_SOCKET, SO_REUSEADDR, &on, sizeof on) == 0 &&
        ::bind(listener.get(), one->ai_addr, one->ai_addrlen) == 0 && ::listen(listener.get(), SOMAXCONN) == 0) {
      return listener;
    }
    error = errno;
  }
  throw refused(code(error));
}

// The one that the system chose for port 0.
std::string port_of(const cli::UniqueFd& listener) {
  struct sockaddr_storage at{};
  socklen_t size = sizeof at;
  std::array<char, NI_MAXSERV> port{};
  auto* address = reinterpret_cast<struct sockaddr*>(&at);  // NOLINT: how the system says an address
  if (::getsockname(listener.get(), address, &size) != 0 ||
      ::getnameinfo(address, size, nullptr, 0, port.data(), port.size(), NI_NUMERICSERV) != 0) {
    throw Ended{cli::failure("cannot listen: no port", cli::kRefused)};
  }
  return port.data();
}

std::string allowed(const std::vector<Found>& found) {
  std::vector<std::string> all{"OPTIONS"};
  for (const Found& one : found) {
    all.push_back(one.route->method);
    if (one.route->method == "GET") all.emplace_back("HEAD");
  }
  std::ranges::sort(all);
  const auto twice = std::ranges::unique(all);
  all.erase(twice.begin(), twice.end());
  std::string out;
  for (const std::string& method : all) out += (out.empty() ? "" : ", ") + method;
  return out;
}

Answer answered(Shared& shared, const Head& head, std::string body, Asked& asked) {
  const auto [path, query] = target_of(head.target);
  const auto found = shared.routes.find(path);
  if (!found) return bad("the path is not UTF-8, percent-encoded");
  if (found->empty()) return wrong(404, "NotFound");
  if (head.method == "OPTIONS") return {.status = 204, .headers = {{"Allow", allowed(*found)}}};
  const std::string method = head.method == "HEAD" ? "GET" : head.method;
  const auto one = std::ranges::find(*found, method, [](const Found& f) { return f.route->method; });
  if (one == found->end()) {
    Answer answer = wrong(405, "MethodNotAllowed");
    answer.headers.emplace_back("Allow", allowed(*found));
    return answer;
  }
  asked.route = one->route;
  if (method != "GET" && is_of_another_site(head)) return wrong(403, "CrossSite");
  if (method == "GET" && (!body.empty() || head.header("transfer-encoding"))) return bad("a GET has no body");
  if (!body.empty() && !is_json(head)) {
    return wrong(415, "UnsupportedMediaType", {{"why", as_json("a body is Content-Type: application/json")}});
  }
  auto asking = std::make_unique<Asking>(shared.routes, shared.app, *one->route, key_of(shared.routes.callers, head),
                                         Sent{.path = one->words, .query = query, .body = std::move(body)});
  auto told = asking->done();
  shared.inbox.put(std::move(asking));
  Done done = told.get();
  asked.by = std::move(done.by);
  asked.stop = std::move(done.stop);
  return std::move(done.answer);
}

// Says that there is no room, when that can be said at once.
void turn_away(const cli::UniqueFd& socket) {
  const Answer answer = wrong(503, "Busy");
  const std::string bytes = written(answer, false, true);
  [[maybe_unused]] const ssize_t sent = ::send(socket.get(), bytes.data(), bytes.size(), MSG_DONTWAIT);
  note({}, answer);
}

void connect(cli::UniqueFd socket, const std::shared_ptr<Shared>& shared) {
  cli::waits::start_thread([socket = std::move(socket), shared]() mutable {
    const Counted one{shared->connections};
    try {
      // Not `std::bind_front`: Clang 20 does not take one for the function of a `Host`.
      const auto answer = [&shared](const Head& head, std::string body, Asked& asked) {
        return answered(*shared, head, std::move(body), asked);
      };
      talk(Wire{std::move(socket)}, {.answer = answer, .open = shared->open, .is_closing = shared->is_closing});
    } catch (const Gone&) {
      // The connection is over.
      return;
    } catch (const std::exception&) {
      // No memory for it, or nobody has the world any more: its connection ends, and no other.
      return;
    }
  });
}

void listen(const cli::UniqueFd& listener, const std::shared_ptr<Shared>& shared) {
  for (;;) {
    cli::UniqueFd socket = kept(::accept(listener.get(), nullptr, nullptr));
    if (!socket) {
      // No more files may be open; some connection ends soon.
      std::this_thread::sleep_for(kClosing);
      continue;
    }
    if (shared->is_closing) continue;
    if (shared->connections >= kMostAtOnce) {
      turn_away(socket);
      continue;
    }
    try {
      connect(std::move(socket), shared);
    } catch (const std::system_error&) {
      // One that no thread is there for is closed.
      continue;
    }
  }
}

}  // namespace

void talk(Wire wire, const Host& host) {
  for (;;) {
    const auto end = Clock::now() + kPatience;
    std::optional<Counted> open;
    Asked asked;
    Answer answer;
    bool is_head = false;
    bool goes_on = false;
    try {
      const Head head = wire.head(end);
      open.emplace(host.open);
      asked = Asked{.method = head.method};
      std::string body = wire.body(head, end);
      try {
        answer = host.answer(head, std::move(body), asked);
      } catch (const std::exception& raised) {
        asked.stop = cli::waits::stop_of(raised);
        answer = stopped();
      }
      is_head = head.method == "HEAD";
      goes_on = head.goes_on;
    } catch (const Bad& bad) {
      answer = Answer{.status = bad.status};
    }
    const bool is_last = !goes_on || host.is_closing;
    const auto noted = [&] {
      note(asked, answer);
    };
    try {
      wire.write(written(answer, is_head, is_last));
    } catch (const Gone&) {
      noted();
      throw;
    }
    noted();
    if (!is_last) continue;
    open.reset();
    return wire.end();
  }
}

cli::Output serve(const cli::waits::App& app, const std::vector<std::string_view>& args) {
  const At at = place(args);
  const auto shared = std::make_shared<Shared>(app.manifest);
  const auto bell = std::make_shared<const cli::waits::Bell>();
  // Listens first: whoever sees that it has its place may ask it to stop.
  const cli::waits::Signals signals{*bell};
  Desk desk{app, *bell};
  const auto is_told = [&] {
    return signals.came();
  };
  desk.sender().stay(is_told);
  // What is due comes first, and a store that nobody can read is told before anybody asks.
  std::optional<cli::waits::Left> first = desk.first(is_told);
  if (!first) return {};
  cli::waits::Left left = *std::move(first);

  cli::UniqueFd listener = listen_at(at);
  const std::string shown = at.host.contains(':') ? "[" + at.host + "]" : at.host;
  cli::write_all(STDERR_FILENO, "listening on http://" + shown + ":" + port_of(listener) + "\n");
  cli::waits::start_thread([listener = std::move(listener), shared] { listen(listener, shared); });
  // A signal and a reply from the outside ring; whoever waits for requests hears of both.
  cli::waits::start_thread([bell, signals, shared] {
    for (;;) {
      bell->wait(std::chrono::hours{1});
      if (signals.came()) shared->is_closing = true;
      shared->inbox.wake();
    }
  });

  cli::waits::Late late;
  auto& turns = desk.sender().turns();
  auto& calls = turns.calls();
  // Told to end, it waits until then for the calls to the outside that are out.
  std::optional<Clock::time_point> end;
  for (;;) {
    late.say(left);
    calls.go_out();
    left.lines = desk.sender().send(std::move(left.lines));
    const bool is_closing = shared->is_closing;
    if (is_closing && !end) {
      calls.close();
      end = Clock::now() + cli::waits::kLast;
    }
    const bool is_answered = desk.is_empty() && shared->open == 0;
    if (is_closing && is_answered && (!calls.is_out() || Clock::now() >= *end)) {
      desk.sender().finish();
      return {};
    }
    if (!left.more && desk.is_empty() && !turns.changed() && !calls.is_ready()) {
      const milliseconds wait = cli::waits::until(app.clock.now(), left.next);
      shared->inbox.wait(is_closing ? std::min(wait, kClosing) : wait);
    }
    while (desk.has_room()) {
      auto asking = shared->inbox.take();
      if (asking == nullptr) break;
      desk.ask(std::move(asking));
    }
    const bool is_due =
        left.more || turns.changed() || calls.is_ready() || cli::waits::until(app.clock.now(), left.next).count() <= 0;
    if (is_due || !desk.is_empty()) left = desk.turn();
  }
}

}  // namespace lib::http
