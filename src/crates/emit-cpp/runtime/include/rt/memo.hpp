// `@memo(size: n)`: the results of a pure function that were computed last, by its arguments.
#ifndef RT_MEMO_HPP
#define RT_MEMO_HPP

#include <deque>
#include <map>
#include <tuple>

#include "rt/value.hpp"

namespace rt {

template <class Result, class... Args>
class Memo {
 public:
  explicit Memo(std::size_t size) : size_(size) {}

  // The result kept for these arguments, or the one of `compute`, which may call the function itself. What fails is
  // computed again.
  template <class F>
  Result of(const Args&... args, F&& compute) {
    std::tuple<Args...> key{args...};
    if (const auto kept = results_.find(key); kept != results_.end()) return kept->second;
    Result result = compute();
    // A call that `compute` made of the same arguments has kept them already.
    if (results_.emplace(key, result).second) order_.push_back(std::move(key));
    while (order_.size() > size_) {
      results_.erase(order_.front());
      order_.pop_front();
    }
    return result;
  }

 private:
  std::size_t size_;
  std::map<std::tuple<Args...>, Result> results_;
  // The oldest first.
  std::deque<std::tuple<Args...>> order_;
};

}  // namespace rt

#endif  // RT_MEMO_HPP
