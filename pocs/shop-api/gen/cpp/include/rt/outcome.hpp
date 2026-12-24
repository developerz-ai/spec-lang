// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// `try_call(x)`: how a call ended, as a value.
#ifndef RT_OUTCOME_HPP
#define RT_OUTCOME_HPP

#include <variant>

#include "rt/value.hpp"

namespace rt {

// `Ok(value)` or `Err(failure)`, ordered in this order.
template <class T>
class Outcome {
 public:
  using Value = T;

  static Outcome of(T value) {
    return Outcome{Held{std::in_place_index<0>, std::move(value)}};
  }
  static Outcome refused(Failure failure) {
    return Outcome{Held{std::in_place_index<1>, std::move(failure)}};
  }

  bool ok() const {
    return held_.index() == 0;
  }
  const T& value() const {
    return std::get<0>(held_);
  }
  const Failure& failure() const {
    return std::get<1>(held_);
  }
  // The value, or the failure thrown.
  T get() const {
    if (!ok()) throw failure();
    return value();
  }

  friend std::strong_ordering operator<=>(const Outcome&, const Outcome&) = default;
  friend bool operator==(const Outcome&, const Outcome&) = default;
  friend Text show(const Outcome& outcome) {
    return outcome.ok() ? "Ok(" + str(outcome.value()) + ")" : "Err(" + str(outcome.failure()) + ")";
  }

 private:
  using Held = std::variant<T, Failure>;
  explicit Outcome(Held held) : held_(std::move(held)) {}
  Held held_;
};

// A rule that fails has put back what it wrote. A stop is not caught.
template <class F>
auto try_call(F&& call) -> Outcome<std::decay_t<std::invoke_result_t<F>>> {
  using Result = Outcome<std::decay_t<std::invoke_result_t<F>>>;
  try {
    return Result::of(call());
  } catch (const Failure& failure) {
    return Result::refused(failure);
  }
}

}  // namespace rt

#endif  // RT_OUTCOME_HPP
