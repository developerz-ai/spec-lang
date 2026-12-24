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

}  // namespace

std::optional<rt::Data> call(std::string_view name, std::string_view key, const std::vector<rt::Data>& args) {
  const auto ms = static_cast<long long>(args.at(1).integer().value());
  const std::string said = std::string{name} + " " + std::string{key} + "\n";
  log("ask " + said);
  std::this_thread::sleep_for(std::chrono::milliseconds{ms < 0 ? -ms : ms});
  log("end " + said);
  if (ms < 0) return std::nullopt;
  if (name == "slow.say") return rt::Data{args[0].text() + "!"};
  rt::Int letters{0};
  for (const auto& word : args[0].items()) letters = letters + rt::size(word.text());
  return rt::Data::fields(0, {rt::Data{rt::Int::of_size(args[0].items().size())}, rt::Data{letters}});
}

}  // namespace lib::slow
