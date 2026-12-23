// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/digest.hpp"

#include <bit>

#include "rt/random.hpp"

namespace rt::test {

namespace {
constinit thread_local std::string* recording = nullptr;
}  // namespace

std::uint64_t fnv1a(std::uint64_t hash, std::string_view bytes) {
  for (const char c : bytes) {
    hash ^= static_cast<unsigned char>(c);
    hash *= 0x00000100000001b3ULL;
  }
  return hash;
}

std::uint64_t seed_for(std::uint64_t base, std::string_view name, std::uint64_t index) {
  Rng rng{fnv1a(kFnvOffset, name) ^ std::rotl(base, 17) ^ (index * 0x9E3779B97F4A7C15ULL)};
  return rng.next();
}

std::string Digest::hex() const {
  std::string out(16, '0');
  for (std::size_t i = 0; i < out.size(); ++i) out[i] = "0123456789abcdef"[(hash_ >> (60 - 4 * i)) & 0xFU];
  return out;
}

Recording::Recording(std::string& lines) : before_(recording) {
  recording = &lines;
}
Recording::~Recording() {
  recording = before_;
}

void record(const std::string& lines) {
  if (recording != nullptr) *recording += lines;
}

}  // namespace rt::test
