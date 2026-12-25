// The `http` library's runtime for C++ (libs/http/real/cpp): tests of what a request can cost the others, over the
// manifest of the app that it was built into.
#include "lib/http/desk.hpp"

#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <array>
#include <atomic>
#include <chrono>
#include <cstdlib>
#include <ctime>
#include <filesystem>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>

#include "lib/cli/shell.hpp"
#include "lib/cli/waits/calls.hpp"
#include "lib/cli/waits/turn.hpp"
#include "lib/http/request.hpp"
#include "lib/http/routes.hpp"
#include "lib/http/serve.hpp"
#include "program/manifest.hpp"

namespace {

int failures = 0;

void expect(bool holds, std::string_view what) {
  if (holds) return;
  ++failures;
  std::cerr << "FAIL " << what << "\n";
}

// Somebody who has others beside them.
class Asked final : public lib::cli::waits::Request {
 public:
  explicit Asked(bool raises) : raises_(raises) {}

  bool is_done() const override {
    return is_made || !code.empty();
  }
  // Before it raises it says a line.
  void make(lib::cli::waits::Held& held) override {
    if (raises_) {
      held.machine.use(held.machine.out).line(rt::Text{"lost"});
      throw std::out_of_range{"a test"};
    }
    is_made = true;
  }
  bool stopped(const std::string& with) override {
    code = with;
    return true;
  }

  bool is_made = false;
  std::string code;

 private:
  bool raises_;
};

void what_is_raised_costs_the_request_that_it_came_of() {
  const lib::cli::waits::App app{program::app(), program::waits(), std::nullopt, lib::cli::waits::Clock{""}};
  const lib::cli::waits::Bell bell;
  lib::cli::waits::Turns turns{app, bell, std::chrono::milliseconds{0}};
  Asked raises{true};
  Asked other{false};
  const auto left = turns.take({&raises, &other}, 0, [](const auto&) {});
  expect(left.lines.empty(), "what it said is undone");
  expect(raises.code == "E-RUNTIME", "it is told of a stop");
  expect(other.is_made && other.code.empty(), "the one behind it is made");
}

// The maker of a call has died when its lock is free. Where nobody can look, it lives.
void a_maker_that_nobody_can_look_at_lives() {
  std::string dir = (std::filesystem::temp_directory_path() / "lib-http-XXXXXX").string();
  expect(::mkdtemp(dir.data()) != nullptr, "a folder of its own");
  const std::filesystem::path lock = dir + "/store.call.7.lock";
  const lib::cli::waits::Bell bell;
  lib::cli::waits::Calls calls{dir + "/store", program::waits(), bell};
  calls.go_back({.out = {}, .taken = {}, .others = {rt::Int{7}}});
  expect(calls.is_ready(), "one whose lock is free is gone");
  std::filesystem::remove(lock);
  std::filesystem::create_directory(lock);
  expect(!calls.is_ready(), "one whose lock cannot be opened lives");
  std::filesystem::remove_all(dir);
}

// Both ends of a connection of this machine with itself.
std::array<lib::cli::UniqueFd, 2> connection() {
  const lib::cli::UniqueFd listener{::socket(AF_INET, SOCK_STREAM, 0)};
  struct sockaddr_in at{};
  at.sin_family = AF_INET;
  at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  auto* address = reinterpret_cast<struct sockaddr*>(&at);  // NOLINT: how the system says an address
  socklen_t size = sizeof at;
  lib::cli::UniqueFd client{::socket(AF_INET, SOCK_STREAM, 0)};
  const bool is_there = ::bind(listener.get(), address, size) == 0 && ::listen(listener.get(), 1) == 0 &&
                        ::getsockname(listener.get(), address, &size) == 0 &&
                        ::connect(client.get(), address, size) == 0;
  expect(is_there, "a connection of this machine with itself");
  return {std::move(client), lib::cli::UniqueFd{::accept(listener.get(), nullptr, nullptr)}};
}

void what_is_raised_on_a_connection_is_a_500_to_its_request() {
  auto [client, server] = connection();
  const std::string_view asks =
      "GET /a HTTP/1.1\r\nHost: a\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n";
  expect(lib::cli::write_all(client.get(), asks), "two requests are sent");
  ::shutdown(client.get(), SHUT_WR);
  std::atomic<std::size_t> open = 0;
  const std::atomic<bool> is_closing = false;
  const auto raises = [](const auto&, const auto&, auto&) -> lib::http::Answer {
    throw std::out_of_range{"a test"};
  };
  lib::http::talk(lib::http::Wire{std::move(server)}, {.answer = raises, .open = open, .is_closing = is_closing});
  std::string heard;
  std::array<char, 4096> some{};
  for (ssize_t n = 0; (n = ::read(client.get(), some.data(), some.size())) > 0;) {
    heard.append(some.data(), static_cast<std::size_t>(n));
  }
  const std::string_view status = "HTTP/1.1 500 ";
  const std::size_t first = heard.find(status);
  expect(first == 0 && heard.find(status, first + 1) != std::string::npos, "each of them has a 500");
  expect(open == 0, "and none is open");
}

void a_bug_of_a_runtime_is_said_without_its_message() {
  expect(lib::cli::bug_of(std::out_of_range{"SECRET-1-"}) == "E-RUNTIME: std::out_of_range", "it says its type alone");
}

// Far more than a head has room for, so that a second look at all names for each of them takes minutes of a processor.
void a_name_of_a_query_costs_the_same_behind_many() {
  constexpr int kNames = 200'000;
  std::string names;
  std::string same;
  for (int i = 0; i < kNames; ++i) {
    names += "n" + std::to_string(i) + "&";
    same += "n&";
  }
  const std::clock_t began = std::clock();
  int refused = 0;
  for (const std::string& query : {names, same}) {
    try {
      lib::http::arguments(lib::http::Route{}, {.query = query}, std::nullopt);
    } catch (const lib::http::Refused&) {
      ++refused;
    }
  }
  expect(refused == 2, "no parameter has such a name");
  expect(std::clock() - began < 10 * CLOCKS_PER_SEC, "it takes no second look at all names");
}

}  // namespace

int main() {
  what_is_raised_costs_the_request_that_it_came_of();
  a_maker_that_nobody_can_look_at_lives();
  what_is_raised_on_a_connection_is_a_500_to_its_request();
  a_bug_of_a_runtime_is_said_without_its_message();
  a_name_of_a_query_costs_the_same_behind_many();
  return failures == 0 ? 0 : 1;
}
