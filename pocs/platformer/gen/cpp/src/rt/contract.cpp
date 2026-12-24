// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
#include "rt/contract.hpp"

namespace rt {

namespace {
constexpr int kNone = -1;
constinit thread_local int drawn_rule = kNone;
}  // namespace

Drawn::Drawn(int rule) {
  drawn_rule = rule;
}
Drawn::~Drawn() {
  drawn_rule = kNone;
}
bool Drawn::is(int rule) {
  if (drawn_rule != rule) return false;
  drawn_rule = kNone;
  return true;
}

void broken_pre(const char* pre, bool drawn) {
  if (drawn) throw Unmade{};
  stop("E-CLAIM-PRE", Text{"a `@pre` does not hold, "} + pre);
}
void broken_post(const char* post) {
  stop("E-CLAIM-POST", Text{"a `@post` does not hold, "} + post);
}

}  // namespace rt
