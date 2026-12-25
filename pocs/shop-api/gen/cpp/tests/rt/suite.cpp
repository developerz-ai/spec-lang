// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/suite.hpp"

#include <charconv>
#include <iostream>
#include <string_view>

namespace rt::test {

namespace {

bool any_red = false;
bool hides_values = false;
const std::string hidden = "not said, for the program has values with a label: `spec-lang test` says it without them";

std::string json(const std::string& text) {
  std::string out = "\"";
  for (const char c : text) {
    const auto byte = static_cast<unsigned char>(c);
    if (c == '"' || c == '\\') {
      out += '\\';
      out += c;
    } else if (byte < 0x20) {
      out += "\\u00";
      out += "0123456789abcdef"[byte >> 4];
      out += "0123456789abcdef"[byte & 0xF];
    } else {
      out += c;
    }
  }
  return out + "\"";
}

// Exactly one number and nothing else.
std::optional<std::uint64_t> number(std::string_view text) {
  std::uint64_t n = 0;
  const auto [end, error] = std::from_chars(text.data(), text.data() + text.size(), n);
  if (error != std::errc{} || end != text.data() + text.size()) return std::nullopt;
  return n;
}

// `--shard <i>/<n>`, with 0 <= i < n.
bool read_shard(std::string_view text, Config& config) {
  const std::size_t slash = text.find('/');
  if (slash == std::string_view::npos) return false;
  const auto i = number(text.substr(0, slash));
  const auto n = number(text.substr(slash + 1));
  if (!i || !n || *i >= *n) return false;
  config.shard = *i;
  config.shards = *n;
  return true;
}

bool read_option(std::string_view name, std::string_view value, Config& config) {
  if (name == "--shard") return read_shard(value, config);
  std::uint64_t* const count = name == "--seed"     ? &config.seed
                               : name == "--runs"   ? &config.runs
                               : name == "--traces" ? &config.traces
                               : name == "--steps"  ? &config.steps
                               : name == "--prefix" ? &config.prefix
                                                    : nullptr;
  const auto n = number(value);
  if (count == nullptr || !n) return false;
  *count = *n;
  return true;
}

}  // namespace

int run_checks(int argc, char** argv, const std::function<void(const Config&)>& checks, bool hides) {
  hides_values = hides;
  Config config;
  for (int i = 1; i < argc; i += 2) {
    if (i + 1 < argc && read_option(argv[i], argv[i + 1], config)) continue;
    std::cerr << "error: " << argv[i] << (i + 1 < argc ? std::string{" "} + argv[i + 1] : "")
              << "\nusage: [--shard <i>/<n>] [--seed N] [--runs N] [--traces N] [--steps N] [--prefix N]\n";
    return 2;
  }
  budget::with_stack([&] { checks(config); });
  std::cout.flush();
  return any_red ? 1 : 0;
}

Diag current_diag() {
  try {
    throw;
  } catch (const Stop& s) {
    return Diag{s.code, s.message};
  } catch (const Blocked& b) {
    return Diag{b.code, b.message};
  } catch (const CheckFailed& c) {
    return Diag{"F-TEST", c.message};
  } catch (const Failure& f) {
    return Diag{"F-TEST", "failed with " + show(f)};
  } catch (const std::exception& e) {
    return Diag{"E-RUNTIME", e.what()};
  }
}

Answer refuses(Thunk<void> subject, Thunk<Failure> wanted) {
  std::optional<Failure> got;
  Answer answer;
  try {
    subject();
    answer.reply = "a value";
  } catch (const Failure& refusal) {
    got = refusal;
    answer.reply = str(refusal);
  }
  const Failure want = wanted();
  answer.wanted = str(want);
  answer.holds = got && got->name == want.name && (want.data.empty() || got->data == want.data);
  return answer;
}

void step(const Answer& answer) {
  record(answer.reply + "\n");
  if (!answer.holds) throw CheckFailed{"the step gave " + answer.reply + ", expected " + answer.wanted};
}

bool make(const Event& event, Thunk<void> call) {
  const Drawn drawn{event.rule};
  try {
    call();
  } catch (const Unmade&) {
    return false;
  }
  return true;
}

void report_pass(const std::string& check, const Digest& seen) {
  std::cout << "{\"check\": " << json(check) << ", \"status\": \"pass\", \"digest\": \"" << seen.hex() << "\"}\n";
}

Weight weight(const Diag& diag) {
  if (diag.code == "B-FOREIGN") return Weight::Foreign;
  return diag.code == "F-BLOCKED" ? Weight::Hole : Weight::Failed;
}

void report(const std::string& check, const Diag& diag) {
  const bool failed = weight(diag) == Weight::Failed;
  const std::string& message = failed && hides_values ? hidden : diag.message;
  any_red = any_red || weight(diag) != Weight::Foreign;
  std::cout << "{\"check\": " << json(check) << ", \"status\": \"" << (failed ? "fail" : "blocked")
            << "\", \"code\": " << json(diag.code) << ", \"diagnostic\": " << json(message) << "}\n";
}

}  // namespace rt::test
