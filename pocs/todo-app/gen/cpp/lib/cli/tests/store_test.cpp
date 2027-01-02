// The `cli` library's runtime for C++ (libs/cli/real/cpp): its own tests, over the manifest of the app it was
// built into. The store's format round trips, the reader is strict, the file is replaced whole, and a lock
// that is held is reported, never waited out silently.
#include <sys/wait.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>

#include "lib/cli/args.hpp"
#include "lib/cli/codec.hpp"
#include "lib/cli/file.hpp"
#include "lib/cli/json.hpp"
#include "lib/cli/main.hpp"
#include "program/machine.hpp"
#include "program/manifest.hpp"
#include "rt/text.hpp"

namespace {

int failures = 0;

void expect(bool holds, const char* what) {
  if (!holds) {
    ++failures;
    std::cerr << "FAIL " << what << "\n";
  }
}

// A directory of its own, removed when the test ends.
class TempDir {
 public:
  TempDir() {
    std::string pattern = (std::filesystem::temp_directory_path() / "lib-cli-XXXXXX").string();
    if (::mkdtemp(pattern.data()) == nullptr) std::abort();
    path_ = pattern;
  }
  TempDir(const TempDir&) = delete;
  TempDir& operator=(const TempDir&) = delete;
  ~TempDir() {
    std::error_code ignored;
    std::filesystem::remove_all(path_, ignored);
  }
  std::string file(const std::string& name) const {
    return (path_ / name).string();
  }

 private:
  std::filesystem::path path_;
};

void the_initial_world_round_trips() {
  const auto& app = program::app();
  const program::Machine machine;
  std::string bytes;
  try {
    bytes = lib::cli::encode_world(app, app.world(machine));
  } catch (const lib::cli::Full&) {
    return;  // A state may begin with a value that no store takes.
  }
  expect(bytes.ends_with("}\n") && bytes.starts_with("{\"version\":1"), "the store is one line, version first");
  const auto json = lib::cli::read_json(bytes);
  expect(json.has_value(), "what was written is JSON");
  if (!json) return;
  expect(lib::cli::encode_world(app, lib::cli::decode_world(app, *json)) == bytes,
         "a read then a write gives the same bytes");
}

void the_reader_is_strict() {
  using lib::cli::read_json;
  expect(!read_json(""), "an empty file is not JSON");
  expect(!read_json("{\"a\":1,\"a\":2}"), "a key twice is refused");
  expect(!read_json("\"\\ud800\""), "a lone surrogate is refused");
  expect(!read_json("[1,]"), "a trailing comma is refused");
  expect(!read_json("01"), "a leading zero is refused");
  expect(!read_json("{} x"), "trailing characters are refused");
  const auto exact = read_json("9007199254740993");
  expect(exact && exact->integer == rt::Int{9007199254740993LL}, "an integer above 2^53 is kept exact");
  const auto fraction = read_json("1.0");
  expect(fraction && !fraction->integer, "1.0 is not an integer");
  const auto pair = read_json("\"\\ud83d\\ude00\"");
  expect(pair && pair->string == "\xF0\x9F\x98\x80", "a surrogate pair is one code point");
  expect(!rt::unicode::is_well_formed("\xC0\x80") && !rt::unicode::is_well_formed("\xED\xA0\x80") &&
             rt::unicode::is_well_formed("\xE4\xB8\xAD"),
         "UTF-8 is checked strictly");
}

// Why the app does not take the document: `unfit`, the reason it gives about a state, or nothing when it takes it.
std::string refusal(const char* text) {
  const auto json = lib::cli::read_json(text);
  if (!json) return "not JSON";
  try {
    lib::cli::decode_world(program::app(), *json);
  } catch (const lib::cli::Unfit&) {
    return "unfit";
  } catch (const lib::cli::OtherVersion& later) {
    return later.why;
  } catch (const lib::cli::OtherStates& other) {
    return other.why;
  }
  return {};
}

void a_store_of_another_shape_is_unreadable() {
  for (const char* text : {"{\"version\":2}", "{\"version\":2,\"no such state\":0}"}) {
    expect(refusal(text) == "format 2, and this program knows 1: build it with a later spec-lang",
           "a store of a later format says so, whatever it holds");
  }
  for (const char* text : {"{}", "[]", "{\"version\":0}"}) {
    expect(refusal(text) == "unfit", "a document of another shape is not a world");
  }
  expect(refusal("{\"version\":1,\"no such state\":0}") == "unknown state \"no such state\"",
         "a state the app does not store is named");
  if (!program::app().states.empty()) {
    expect(refusal("{\"version\":1}").starts_with("no state \""), "a state the store lacks is named");
  }
}

void the_file_is_replaced_whole() {
  const TempDir dir;
  const std::string path = dir.file("store.json");
  const auto missing = lib::cli::read_file(path);
  expect(missing && !missing->has_value(), "a missing store reads as absent");
  expect(lib::cli::replace_atomically(path, "one\n").has_value(), "the first write succeeds");
  expect(lib::cli::replace_atomically(path, "two\n").has_value(), "a second write replaces it");
  const auto read = lib::cli::read_file(path);
  expect(read && read->has_value() && **read == "two\n", "the file holds the last bytes written");
  std::size_t files = 0;
  for ([[maybe_unused]] const auto& entry :
       std::filesystem::directory_iterator(std::filesystem::path(path).parent_path())) {
    ++files;
  }
  expect(files == 1, "no temporary file is left behind");
  expect(!lib::cli::replace_atomically(dir.file("no/such/dir/store.json"), "x").has_value(),
         "a directory that does not exist is unwritable");
  expect(!lib::cli::read_file(dir.file("")).has_value(), "a directory is not a readable store");
}

void what_a_killed_process_left_is_removed() {
  const TempDir dir;
  const pid_t child = ::fork();
  if (child == 0) ::_exit(0);
  ::waitpid(child, nullptr, 0);
  const std::string gone = std::to_string(child) + ".tmp";
  const std::string lives = std::to_string(::getpid()) + ".tmp";
  const std::array left{"store." + gone, "store." + lives, "store.5." + gone, "other." + gone};
  for (const std::string& name : left) std::ofstream{dir.file(name)} << "half";
  lib::cli::sweep(dir.file("store"));
  expect(!std::filesystem::exists(dir.file(left[0])), "the half of one that is gone is removed");
  expect(std::filesystem::exists(dir.file(left[1])), "that of one that lives stays");
  expect(std::filesystem::exists(dir.file(left[2])) && std::filesystem::exists(dir.file(left[3])),
         "and so do those of other stores");
}

void a_held_lock_is_contended() {
  const TempDir dir;
  const std::string path = dir.file("store.json.lock");
  constexpr std::chrono::milliseconds brief{30};
  {
    const auto held = lib::cli::acquire(path, lib::cli::LockMode::Exclusive, brief);
    expect(held.has_value(), "a free lock is had");
    const auto second = lib::cli::acquire(path, lib::cli::LockMode::Shared, brief);
    expect(!second && second.error() == lib::cli::StoreError::Contended, "a held lock is Contended after the wait");
  }
  const auto shared = lib::cli::acquire(path, lib::cli::LockMode::Shared, brief);
  const auto also = lib::cli::acquire(path, lib::cli::LockMode::Shared, brief);
  expect(shared.has_value() && also.has_value(), "two readers share the lock once it is released");
}

void help_and_usage_need_no_store() {
  const auto& app = program::app();
  const auto none = lib::cli::run(app, {}, "/nonexistent/dir/store.json");
  expect(none.code == lib::cli::kUsage && none.out.empty() && none.err.starts_with("usage: "),
         "no arguments: help on standard error, exit 2");
  const auto help = lib::cli::run(app, {"--help"}, "/nonexistent/dir/store.json");
  expect(help.code == 0 && help.err.empty() && help.out == none.err,
         "--help: the same text on standard output, exit 0");
  const auto unknown = lib::cli::run(app, {"no-such-command"}, "/nonexistent/dir/store.json");
  const bool hides = std::ranges::any_of(lib::cli::commands(app), &lib::cli::Command::hides);
  const std::string said = hides ? "argument 1: unknown command" : "unknown command \"no-such-command\"";
  expect(unknown.code == lib::cli::kUsage && unknown.err == "error: " + said + "\n",
         "an unknown command is a usage error");
}

}  // namespace

int main() {
  the_initial_world_round_trips();
  the_reader_is_strict();
  a_store_of_another_shape_is_unreadable();
  the_file_is_replaced_whole();
  what_a_killed_process_left_is_removed();
  a_held_lock_is_contended();
  help_and_usage_need_no_store();
  if (failures == 0) std::cout << "lib/cli: every test passed\n";
  return failures == 0 ? 0 : 1;
}
