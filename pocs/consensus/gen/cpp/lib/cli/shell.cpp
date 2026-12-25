// The `cli` library's runtime for C++ (libs/cli/real/cpp): what a user of the shell sees, whatever the app does.
#include "lib/cli/shell.hpp"

#include <cxxabi.h>
#include <unistd.h>

#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <memory>
#include <typeinfo>

namespace lib::cli {

Output failure(std::string_view message, int code) {
  return {{}, "error: " + std::string{message} + "\n", code};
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

std::string bin_of(const rt::meta::App& app) {
  const rt::meta::Note* note = app.note("cli", "bin");
  const rt::meta::NoteValue* name = note == nullptr ? nullptr : note->arg("name");
  return name == nullptr ? app.name : name->text;
}

std::string variable(const rt::meta::App& app, std::string_view name) {
  std::string of = bin_of(app) + "_" + std::string{name};
  std::ranges::transform(of, of.begin(),
                         [](unsigned char c) { return c == '-' ? '_' : static_cast<char>(std::toupper(c)); });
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
