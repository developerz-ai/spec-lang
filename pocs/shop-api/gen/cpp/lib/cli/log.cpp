// The `cli` library's runtime for C++ (libs/cli/real/cpp): the calls of an app, written down for `spec-lang retrace`.
#include "lib/cli/log.hpp"

#include <fcntl.h>
#include <sys/stat.h>

#include <algorithm>
#include <cstdint>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/codec.hpp"
#include "lib/cli/shell.hpp"

namespace lib::cli {

namespace {

std::string json_text(std::string_view text) {
  std::string out;
  quote(out, text);
  return out;
}

// FNV-1a, 64 bits, as 16 digits.
std::string hash(std::string_view bytes) {
  std::uint64_t h = 0xcbf29ce484222325;
  for (const char c : bytes) h = (h ^ static_cast<unsigned char>(c)) * 0x100000001b3;
  std::string out;
  for (int shift = 60; shift >= 0; shift -= 4) out.push_back("0123456789abcdef"[(h >> shift) & 0xFU]);
  return out;
}

// A store as a line. No text of JSON has a line feed in it as it is, so all of them are white space.
std::string world_line(const rt::meta::App& app, const std::optional<std::string>& store) {
  if (!store) return {};
  std::string text = app.hidden.world ? "null" : *store;
  std::erase_if(text, [](char c) { return c == '\r' || c == '\n'; });
  return "{\"world\":" + text + "}\n";
}

// What of a call is shown, and the names of the rest.
class Shown {
 public:
  Shown(const rt::meta::App& app, const rt::meta::Callable& rule) {
    if (const auto of = app.hidden.calls.find(rule.qualified); of != app.hidden.calls.end()) labelled_ = &of->second;
  }

  [[nodiscard]] bool labelled(const std::string& name) const {
    return labelled_ != nullptr && std::ranges::find(*labelled_, name) != labelled_->end();
  }

  // `,"name":value`, or nothing and the name is among the hidden.
  std::string member(const std::string& key, const std::string& name, rt::meta::TypeRef type,
                     const std::optional<rt::Data>& value) {
    if (value && !labelled(name)) {
      std::string out = "," + json_text(key) + ":";
      try {
        encode(out, (*type)(), *value);
        return out;
      } catch (const Full&) {
      }
    }
    hidden_ += "," + json_text(name);
    return {};
  }

  [[nodiscard]] const std::string& hidden() const noexcept {
    return hidden_;
  }

 private:
  const std::vector<std::string>* labelled_ = nullptr;
  std::string hidden_;
};

// A list without the comma before its first.
std::string unled(const std::string& list) {
  return list.empty() ? list : list.substr(1);
}

// The lines of a call; `first`: the log is empty.
std::string lines_of(const rt::meta::App& app, const Logged& call, bool first) {
  Shown shown{app, call.rule};
  std::string args;
  for (std::size_t i = 0; i < call.rule.params.size(); ++i) {
    const rt::meta::Param& p = call.rule.params[i];
    if (call.args.at(i) || shown.labelled(p.name)) args += shown.member(p.name, p.name, p.type, call.args.at(i));
  }
  // Whoever makes the calls again cannot make this one, and goes on from what it left.
  const bool unknown = !shown.hidden().empty();
  const std::string gave =
      call.value ? shown.member("ok", "reply", call.rule.result, call.value) : ",\"fails\":" + json_text(call.failed);
  std::string line = "{\"rule\":" + json_text(call.rule.qualified) + ",\"args\":{" + unled(args) + "}" + gave;
  // Whoever knows the program could try short values of a state until the hash is right.
  if (!app.hidden.world || !call.read) line += ",\"from\":\"" + hash(call.read.value_or("")) + "\"";
  if (!shown.hidden().empty()) line += ",\"hidden\":[" + unled(shown.hidden()) + "]";
  const std::string begins = first ? world_line(app, call.read ? call.read : call.initial()) : "";
  return begins + line + "}\n" + (unknown ? world_line(app, call.wrote) : "");
}

}  // namespace

CallLog::CallLog(std::string path) : path_(std::move(path)) {
  if (!path_.empty()) fd_ = UniqueFd{::open(path_.c_str(), O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600)};
}

bool CallLog::add(const rt::meta::App& app, const Logged& call) const {
  if (path_.empty()) return true;
  struct stat file{};
  return ::fstat(fd_.get(), &file) == 0 && write_all(fd_.get(), lines_of(app, call, file.st_size == 0));
}

std::string unlogged(const rt::meta::App& app) {
  if (variable(app, "LOG").empty()) return {};
  return "no log: an app with a store writes one, but no server, and none that waits, reads the clock or draws\n";
}

}  // namespace lib::cli
