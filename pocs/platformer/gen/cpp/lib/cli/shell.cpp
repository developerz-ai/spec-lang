// The `cli` library's runtime for C++ (libs/cli/real/cpp): what a user of the shell sees, whatever the app does.
#include "lib/cli/shell.hpp"

#include <cxxabi.h>
#include <unistd.h>

#include <cstdlib>
#include <format>
#include <memory>
#include <typeinfo>

namespace lib::cli {

Output failure(std::string_view message, int code) {
  return {{}, "error: " + std::string{message} + "\n", code};
}

namespace {

// The code point at `i` of a text that is well formed, and how many bytes it takes.
std::pair<char32_t, std::size_t> sign_at(std::string_view text, std::size_t i) {
  const auto byte = [&](std::size_t at) {
    return static_cast<unsigned char>(text[at]);
  };
  const unsigned first = byte(i);
  if (first < 0x80) return {first, 1};
  const std::size_t size = first < 0xE0 ? 2 : (first < 0xF0 ? 3 : 4);
  char32_t sign = first & (0x7FU >> size);
  for (std::size_t at = i + 1; at < i + size; ++at) sign = (sign << 6U) | (byte(at) & 0x3FU);
  return {sign, size};
}

// Whether it breaks a line, or moves or turns what is on the screen: a control character, or one of the direction.
bool moves(char32_t c) {
  return c < 0x20 || (c >= 0x7F && c < 0xA0) || c == 0x61C || c == 0x200E || c == 0x200F ||
         (c >= 0x2028 && c <= 0x202E) || (c >= 0x2066 && c <= 0x2069);
}

// Such a sign of a value stands there as in a literal.
std::string on_one_line(std::string_view sentence) {
  std::string out;
  for (std::size_t i = 0; i < sentence.size();) {
    const auto [sign, size] = sign_at(sentence, i);
    if (sign == U'\n') {
      out += "\\n";
    } else if (sign == U'\t') {
      out += "\\t";
    } else if (moves(sign)) {
      out += std::format("\\u{{{:X}}}", static_cast<std::uint32_t>(sign));
    } else {
      out += sentence.substr(i, size);
    }
    i += size;
  }
  return out;
}

}  // namespace

Output refused(const rt::meta::App& app, const rt::Failure& failure) {
  const auto sentence = app.sentence_of(failure);
  return cli::failure(failure.name + (sentence ? ": " + on_one_line(*sentence) : ""), kRefused);
}

std::string bug_of(const std::exception& raised) {
  const char* type = typeid(raised).name();
  int status = 0;
  const std::unique_ptr<char, decltype(&std::free)> name{abi::__cxa_demangle(type, nullptr, nullptr, &status),
                                                         &std::free};
  return std::string{"E-RUNTIME: "} + (name ? name.get() : type);
}

Output store_failure(StoreError error, const std::string& path) {
  switch (error) {
    case StoreError::Contended:
      return failure("Contended", kRefused);
    case StoreError::Unreadable:
      return failure("store " + path + ": unreadable", kStore);
    case StoreError::Unwritable:
      return failure("store " + path + ": unwritable", kStore);
    case StoreError::Full:
      return failure("store " + path + ": full", kStore);
  }
  return failure("store " + path + ": unreadable", kStore);
}

// `@store(file(path))`: the path, or nothing when the app keeps no store.
std::optional<std::string> store_file(const rt::meta::App& app) {
  const rt::meta::Note* note = app.note("cli", "store");
  const rt::meta::NoteValue* at = note == nullptr ? nullptr : note->arg("at");
  const rt::meta::NoteValue* path = at == nullptr || at->text != "file" ? nullptr : at->arg("path");
  return path == nullptr ? std::nullopt : std::optional<std::string>{path->text};
}

std::string variable(const rt::meta::App& app, std::string_view name) {
  const std::string of = app.variables + "_" + std::string{name};
  const char* said = std::getenv(of.c_str());
  return said == nullptr ? std::string{} : std::string{said};
}

int finish(const Output& result) {
  if (!write_all(STDERR_FILENO, result.err)) return result.code == 0 ? 1 : result.code;
  if (!write_all(STDOUT_FILENO, result.out)) {
    write_all(STDERR_FILENO, "error: stdout: unwritable\n");  // nothing left to report a failure to
    return 1;
  }
  return result.code;
}

}  // namespace lib::cli
