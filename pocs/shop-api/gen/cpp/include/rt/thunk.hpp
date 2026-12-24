// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What somebody else decides when to evaluate: a lambda of the caller's, known by what it gives. The code that takes one
// is compiled once for a type, and not for each lambda. It lives as long as the call it is handed to.
#ifndef RT_THUNK_HPP
#define RT_THUNK_HPP

#include <concepts>
#include <type_traits>

namespace rt {

template <class T>
class Thunk {
 public:
  template <class F>
    requires(!std::same_as<F, Thunk>)
  Thunk(const F& of) : of_(&of), call_(call<F>) {}  // NOLINT: a lambda is its thunk
  T operator()() const {
    return call_(of_);
  }

 private:
  template <class F>
  static T call(const void* of) {
    return (*static_cast<const F*>(of))();
  }
  const void* of_;
  T (*call_)(const void*);
};

}  // namespace rt

#endif  // RT_THUNK_HPP
