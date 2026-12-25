// The `http` library's runtime for C++ (libs/http/real/cpp): tests of what a request can cost the others, over the
// manifest of the app that it was built into.
#include "lib/http/desk.hpp"

#include <chrono>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>

#include "lib/cli/shell.hpp"
#include "lib/cli/waits/turn.hpp"
#include "lib/http/request.hpp"
#include "lib/http/routes.hpp"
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
  void make([[maybe_unused]] lib::cli::waits::Held& held) override {
    if (raises_) throw std::out_of_range{"a test"};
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
  turns.take({&raises, &other}, [](const auto&) {});
  expect(raises.code == "E-RUNTIME", "it is told of a stop");
  expect(other.is_made && other.code.empty(), "the one behind it is made");
}

void a_bug_of_a_runtime_is_said_without_its_message() {
  expect(lib::cli::bug_of(std::out_of_range{"SECRET-1-"}) == "E-RUNTIME: std::out_of_range", "it says its type alone");
}

// Far more than a head has room for, so that a second look at all names for each of them takes minutes.
void a_name_of_a_query_costs_the_same_behind_many() {
  constexpr int kNames = 200'000;
  std::string names;
  std::string same;
  for (int i = 0; i < kNames; ++i) {
    names += "n" + std::to_string(i) + "&";
    same += "n&";
  }
  const auto began = std::chrono::steady_clock::now();
  int refused = 0;
  for (const std::string& query : {names, same}) {
    try {
      lib::http::arguments(lib::http::Route{}, {.query = query}, std::nullopt);
    } catch (const lib::http::Refused&) {
      ++refused;
    }
  }
  expect(refused == 2, "no parameter has such a name");
  expect(std::chrono::steady_clock::now() - began < std::chrono::seconds{10}, "it takes no second look at all names");
}

}  // namespace

int main() {
  what_is_raised_costs_the_request_that_it_came_of();
  a_bug_of_a_runtime_is_said_without_its_message();
  a_name_of_a_query_costs_the_same_behind_many();
  return failures == 0 ? 0 : 1;
}
