// The `peer` library's runtime for C++ (libs/peer/real/cpp): one run of the `cli` runtime per line.
#include "lib/peer/main.hpp"

#include <cstdlib>
#include <iostream>
#include <string>
#include <string_view>
#include <vector>

#include "lib/cli/main.hpp"

namespace lib::peer {

namespace {

std::vector<std::string_view> split(std::string_view text, char at) {
  std::vector<std::string_view> parts;
  for (std::size_t end = text.find(at); end != std::string_view::npos; end = text.find(at)) {
    parts.push_back(text.substr(0, end));
    text.remove_prefix(end + 1);
  }
  parts.push_back(text);
  return parts;
}

std::string answer(const cli::Output& ran) {
  if (ran.code != 0) {
    const std::string_view why = split(ran.err, '\n').front();
    const std::string_view label = "error: ";
    return "no " + std::string{why.starts_with(label) ? why.substr(label.size()) : why} + "\n";
  }
  std::string said;
  std::vector<std::string_view> lines = split(ran.out, '\n');
  lines.pop_back();  // every line ends in a newline, so the last part is empty
  for (const std::string_view line : lines) said += "> " + std::string{line} + "\n";
  return said + "ok\n";
}

}  // namespace

int main(const rt::meta::App& app, int argc, char** argv) {
  const std::string store = argc > 1 ? argv[1] : "";
  for (std::string line; std::getline(std::cin, line);) {
    std::cout << answer(cli::run(app, split(line, '\t'), store)) << std::flush;
  }
  return EXIT_SUCCESS;
}

}  // namespace lib::peer
