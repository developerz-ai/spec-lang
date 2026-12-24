// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// A program that does not end stops with E-RUNTIME. Two counts, per thread: nested calls of functions that can
// reach themselves, which would run the stack out, and `while` turns with those same calls, which would run for
// ever. Generated code counts only there: everything else a program does is finite in its data.
#ifndef RT_BUDGET_HPP
#define RT_BUDGET_HPP

#include <cstdint>
#include <functional>
#include <limits>

namespace rt {

namespace budget {

// Turns and calls one check's machine may take. The engine allows as many evaluation steps, and a turn is at
// least one of those, so nothing it finishes stops here.
inline constexpr std::uint64_t kTurns = 20'000'000;
// Nested calls on a thread of `with_stack`: the engine's limit on nested evaluations. On any other thread a
// tenth, which is what an ordinary stack holds.
inline constexpr std::uint32_t kDepth = 30'000;

inline constinit thread_local std::uint64_t turns_left = std::numeric_limits<std::uint64_t>::max();
inline constinit thread_local std::uint32_t calls_left = kDepth / 10;

// A check begins: its machine gets every turn. An app never calls it, so its turns are not counted to an end.
void refill();
// Runs `work` on a thread of its own whose stack has room for kDepth calls, and returns when it has ended.
void with_stack(const std::function<void()>& work);

[[noreturn]] void out_of_turns();
[[noreturn]] void too_deep();

}  // namespace budget

// One turn of a `while` loop.
inline void tick() {
  if (budget::turns_left == 0) budget::out_of_turns();
  --budget::turns_left;
}

// A call of a function that can reach itself, open for as long as this lives.
class Call {
 public:
  Call() {
    tick();
    if (budget::calls_left == 0) budget::too_deep();
    --budget::calls_left;
  }
  ~Call() {
    ++budget::calls_left;
  }
  Call(const Call&) = delete;
  Call& operator=(const Call&) = delete;
};

}  // namespace rt

#endif  // RT_BUDGET_HPP
