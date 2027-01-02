// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.
// What a run that starts where another one ended has of the handlers there: who answers, what they were told and hold.
#ifndef RT_HANDLERS_HPP
#define RT_HANDLERS_HPP

#include <algorithm>
#include <memory>
#include <utility>
#include <vector>

namespace rt {

inline bool among(const std::vector<int>& numbers, int number) {
  return std::ranges::find(numbers, number) != numbers.end();
}

// What stands becomes what another run ended with, where that is not what it `began` with. False: both changed it, and
// not to the same.
template <class H>
bool takes(std::unique_ptr<H>& stands, const std::unique_ptr<H>& end, const std::unique_ptr<H>& began) {
  std::unique_ptr<H> left = end->goes_on();
  if (left->same(*began) || left->same(*stands)) return true;
  if (!stands->same(*began)) return false;
  stands = std::move(left);
  return true;
}

}  // namespace rt

#endif  // RT_HANDLERS_HPP
