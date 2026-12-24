// The `cli` library's runtime for C++ (libs/cli/real/cpp): the `out` handler of an app. A rule's lines wait
// here until the rule commits; a refused rule takes its lines back with its writes, because the machine
// restores the handler it copied before the rule.
#ifndef LIB_CLI_OUT_HPP
#define LIB_CLI_OUT_HPP

#include <memory>
#include <string>
#include <vector>

#include "program/machine.hpp"

namespace lib::cli {

class BufferedOut final : public program::Out {
 public:
  void line(const rt::Text& text) override;
  // Read by tests only; an app has none.
  rt::Text text() override;
  std::unique_ptr<program::Out> clone() const override;

  // The lines sent since the last take; the handler keeps none.
  std::vector<std::string> take();

 private:
  std::vector<std::string> sent_;
};

// The lines the machine's `out` holds, taken; empty when another handler is installed.
std::vector<std::string> take_lines(program::Machine& machine);
// Each ending in a newline.
std::string text_of(const std::vector<std::string>& lines);

}  // namespace lib::cli

#endif  // LIB_CLI_OUT_HPP
