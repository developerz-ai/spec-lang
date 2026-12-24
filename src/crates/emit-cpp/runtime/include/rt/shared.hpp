// `Atomic[T]`: a place whose changes are one step each, in the order the program names. The step of a whole rule is
// `rt::Atomic`.
#ifndef RT_SHARED_HPP
#define RT_SHARED_HPP

#include <atomic>
#include <compare>
#include <concepts>

#include "rt/value.hpp"

namespace rt {

template <class T>
class Shared {
 public:
  Shared() = default;
  explicit Shared(T value) : cell_(value) {}
  // A copy is a place of its own, which starts with what the other holds.
  Shared(const Shared& other) : cell_(other.get()) {}
  Shared& operator=(const Shared& other) {
    if (this != &other) cell_.store(other.get(), std::memory_order_relaxed);
    return *this;
  }
  ~Shared() = default;

  // What it holds, for one beside whom nobody runs.
  T get() const {
    return cell_.load(std::memory_order_relaxed);
  }
  T load(std::memory_order order) const {
    return cell_.load(order);
  }
  void store(T value, std::memory_order order) {
    cell_.store(value, order);
  }
  // Fails Changed where `old` is not there. That it is not is read in the order's half that reads.
  void replace_if(T old, T value, std::memory_order order) {
    if (!cell_.compare_exchange_strong(old, value, order)) fail("Changed");
  }
  // Gives what was there; the sum goes on at the smallest value past the largest.
  T fetch_add(T n, std::memory_order order)
    requires(!std::same_as<T, bool>)
  {
    return cell_.fetch_add(n, order);
  }

  friend bool operator==(const Shared& a, const Shared& b) {
    return a.get() == b.get();
  }
  friend std::strong_ordering operator<=>(const Shared& a, const Shared& b) {
    return a.get() <=> b.get();
  }

 private:
  std::atomic<T> cell_{};
};

template <class T>
Text show(const Shared<T>& place) {
  return show(place.get());
}

}  // namespace rt

#endif  // RT_SHARED_HPP
