// `Array[T, n]`: a List of a size that never changes.
#pragma once

#include "rt/collections.hpp"

namespace rt {

// The item at `index`; outside breaks the claim that the index is one of the array's, and stops E-CLAIM.
template <class T>
Item<T> item(const List<T>& xs, Int index) {
  const auto i = index.index(xs.size());
  claim(i < xs.size(), "an index of an array");
  return xs[i];
}
template <class T>
typename List<T>::reference item(List<T>& xs, Int index) {
  const auto i = index.index(xs.size());
  claim(i < xs.size(), "an index of an array");
  return xs[i];
}

}  // namespace rt
