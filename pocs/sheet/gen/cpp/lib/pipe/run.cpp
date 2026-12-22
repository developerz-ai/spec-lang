// The `pipe` library's runtime for C++ (libs/pipe/real/cpp): one run of an app.
#include <algorithm>
#include <iostream>
#include <iterator>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

#include "lib/pipe/main.hpp"
#include "program/machine.hpp"

namespace lib::pipe {

namespace {

constexpr int kRefused = 1;
constexpr int kNotText = 2;

// The `out` handler of an app. A refused rule takes back what it wrote, because the machine restores the handler it
// copied before the rule.
class Written final : public program::Out {
 public:
  void write(const rt::Text& text) override {
    text_ += text;
  }
  rt::Text text() override {
    return text_;
  }
  std::unique_ptr<program::Out> clone() const override {
    return std::make_unique<Written>(*this);
  }

 private:
  std::string text_;
};

// How many bytes the character that begins with `lead` has; 0 when none begins so.
std::size_t length_of(unsigned char lead) {
  if (lead < 0x80) return 1;
  if (lead >= 0xC2 && lead < 0xE0) return 2;
  if (lead >= 0xE0 && lead < 0xF0) return 3;
  if (lead >= 0xF0 && lead < 0xF5) return 4;
  return 0;
}

bool is_utf8(std::string_view bytes) {
  for (std::size_t i = 0; i < bytes.size();) {
    const auto at = [&](std::size_t k) {
      return static_cast<unsigned char>(bytes[i + k]);
    };
    const std::size_t length = length_of(at(0));
    if (length == 0 || i + length > bytes.size()) return false;
    for (std::size_t k = 1; k < length; ++k) {
      if ((at(k) & 0xC0) != 0x80) return false;
    }
    // Too long a form, a surrogate, or past the last code point.
    if (at(0) == 0xE0 && at(1) < 0xA0) return false;
    if (at(0) == 0xED && at(1) >= 0xA0) return false;
    if (at(0) == 0xF0 && at(1) < 0x90) return false;
    if (at(0) == 0xF4 && at(1) >= 0x90) return false;
    i += length;
  }
  return true;
}

int refuse(std::string_view message, int code) {
  std::cerr << "error: " << message << "\n";
  return code;
}

}  // namespace

int main(const rt::meta::App& app, int argc, char** argv) {
  const std::string input{std::istreambuf_iterator<char>(std::cin), std::istreambuf_iterator<char>()};
  if (!is_utf8(input)) return refuse("standard input: not UTF-8", kNotText);
  std::vector<rt::Data> words;
  for (int i = 1; i < argc; ++i) {
    if (!is_utf8(argv[i])) return refuse("a word is not UTF-8", kNotText);
    words.emplace_back(rt::Text{argv[i]});
  }
  const auto rule =
      std::ranges::find_if(app.rules, [](const auto& r) { return r.trigger("pipe", "piped") != nullptr; });
  if (rule == app.rules.end()) return refuse("app " + app.name + ": no rule has @on(piped)", kRefused);

  program::Machine machine;
  machine.out = std::make_unique<Written>();
  try {
    rule->call(machine, {rt::Data{rt::Text{input}}, rt::Data::items(std::move(words))});
  } catch (const rt::Failure& refused) {
    return refuse(show(refused).substr(std::string_view{"fail "}.size()), kRefused);
  } catch (const rt::Stop& stopped) {
    return refuse(stopped.code + ": " + stopped.message, kRefused);
  }
  std::cout << machine.out->text() << std::flush;
  return 0;
}

}  // namespace lib::pipe
