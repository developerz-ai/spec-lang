// The primitives on `Array[T, n]`.
#ifndef RT_ARRAY_HPP
#define RT_ARRAY_HPP

#include "rt/collections.hpp"

namespace rt {

// The item at `index`; outside breaks the claim that the index is one of the array's, and stops E-CLAIM.
template <class T, std::size_t n>
const T& item(const Array<T, n>& xs, Int index) {
  const auto i = index.index(n);
  claim(i < n, "an index of an array");
  return xs[i];
}
template <class T, std::size_t n>
T& item(Array<T, n>& xs, Int index) {
  const auto i = index.index(n);
  claim(i < n, "an index of an array");
  return xs[i];
}
// The array with the value everywhere.
template <class T, std::size_t n>
Array<T, n> filled(const std::type_identity_t<T>& value) {
  Array<T, n> out{};
  out.fill(value);
  return out;
}
template <class T, std::size_t n>
List<T> list(const Array<T, n>& xs) {
  return List<T>(xs.begin(), xs.end());
}

}  // namespace rt

#endif  // RT_ARRAY_HPP
