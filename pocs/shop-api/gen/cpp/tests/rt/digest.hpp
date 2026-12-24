// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What a passing check saw, so two runners that agree on it agree on values and not only on verdicts: FNV-1a,
// 64 bits, over lines of text (scripts/corpus/README.md of the toolchain defines them).
#ifndef RT_DIGEST_HPP
#define RT_DIGEST_HPP

#include <cstdint>
#include <string>
#include <string_view>

#include "rt/value.hpp"

namespace rt::test {

inline constexpr std::uint64_t kFnvOffset = 0xcbf29ce484222325ULL;
std::uint64_t fnv1a(std::uint64_t hash, std::string_view bytes);
// The seed of run `index` of the check `name`.
std::uint64_t seed_for(std::uint64_t base, std::string_view name, std::uint64_t index);

class Digest {
 public:
  // Whole lines, each ended by a line feed.
  void add(std::string_view lines) {
    hash_ = fnv1a(hash_, lines);
  }
  // 16 lowercase hex digits.
  std::string hex() const;

 private:
  std::uint64_t hash_ = kFnvOffset;
};

// `<name> = <value>` as a line. A Text is in quotes, as inside any other value.
template <class T>
std::string line(const char* name, const T& value) {
  return std::string{name} + " = " + str(value) + "\n";
}

// While it lives, what this thread records goes to `lines`; then to where it went before.
class Recording {
 public:
  explicit Recording(std::string& lines);
  ~Recording();
  Recording(const Recording&) = delete;
  Recording& operator=(const Recording&) = delete;

 private:
  std::string* before_;
};
// Lines about the test being run; nothing where none is.
void record(const std::string& lines);

}  // namespace rt::test

#endif  // RT_DIGEST_HPP
