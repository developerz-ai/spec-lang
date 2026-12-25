// The `slow` library's runtime for C++ (src/libs/slow/real/cpp): somebody who takes their time.
#include "lib/slow/slow.hpp"

#include <chrono>
#include <cstdlib>
#include <fstream>
#include <string>
#include <thread>

#include "rt/text.hpp"

namespace lib::slow {

namespace {

// A line of its own, whoever else writes at the time.
void log(const std::string& line) {
  if (const char* path = std::getenv("SLOW_LOG")) std::ofstream{path, std::ios::app} << line << std::flush;
}

// What is asked, as the log has it: a word, or several with a space between them.
std::string said(const rt::Data& asked, bool is_word) {
  if (is_word) return asked.text();
  std::string all;
  bool is_first = true;
  for (const auto& word : asked.items()) {
    if (!is_first) all += " ";
    all += word.text();
    is_first = false;
  }
  return all;
}

}  // namespace

std::optional<rt::Data> call(std::string_view name, std::string_view key, const std::vector<rt::Data>& args) {
  const auto ms = static_cast<long long>(args.at(1).integer().value());
  const std::string call = std::string{name} + " " + std::string{key};
  log("ask " + call + " " + std::to_string(ms) + " " + said(args[0], name == "slow.say") + "\n");
  std::this_thread::sleep_for(std::chrono::milliseconds{ms < 0 ? -ms : ms});
  log("end " + call + "\n");
  if (ms < 0) return std::nullopt;
  if (name == "slow.say") return rt::Data{args[0].text() + "!"};
  rt::Int letters{0};
  for (const auto& word : args[0].items()) letters = letters + rt::size(word.text());
  return rt::Data::fields(0, {rt::Data{rt::Int::of_size(args[0].items().size())}, rt::Data{letters}});
}

}  // namespace lib::slow
