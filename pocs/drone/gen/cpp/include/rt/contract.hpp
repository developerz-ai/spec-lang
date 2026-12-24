// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `@pre` and `@post`: what a call owes, and what it promises. One that is false, or that fails, stops the call, and no
// `else` handles a stop.
#ifndef RT_CONTRACT_HPP
#define RT_CONTRACT_HPP

#include "rt/value.hpp"

namespace rt {

// A call that a trace draws, for as long as this lives. Whoever draws it is its caller, who may not make one that the
// rule's own `@pre` rules out: there it is given up by Unmade, which says nothing against the program.
class Drawn {
 public:
  // `rule` is the number of the rule that is called.
  explicit Drawn(int rule);
  ~Drawn();
  Drawn(const Drawn&) = delete;
  Drawn& operator=(const Drawn&) = delete;

  // Whether the call of `rule` that begins is that one. It is once: another that it makes is its body's.
  static bool is(int rule);
};
struct Unmade {};

[[noreturn, gnu::cold]] void broken_pre(const char* pre, bool drawn);
[[noreturn, gnu::cold]] void broken_post(const char* post);

// `@pre(..)`, of a call that is `drawn` or not.
inline void owes(bool holds, const char* pre, bool drawn = false) {
  if (!holds) [[unlikely]]
    broken_pre(pre, drawn);
}

// `@post(..)`.
inline void promises(bool holds, const char* post) {
  if (!holds) [[unlikely]]
    broken_post(post);
}

// `old(..)`: its value before the body. It is read before every call, also where the condition does not come to it.
template <class F>
auto before(F&& value, const char* old) {
  try {
    return value();
  } catch (const Failure&) {
    broken_post(old);
  }
}

}  // namespace rt

#endif  // RT_CONTRACT_HPP
