// A day of the calendar.
#pragma once

#include "rt/value.hpp"

namespace rt {

// Days since 1970-01-01, in the Gregorian calendar also before it was in use.
struct Date {
  Int n;
  friend constexpr std::strong_ordering operator<=>(Date, Date) = default;
  friend constexpr bool operator==(Date, Date) = default;
  // `date"2026-11-24"`.
  friend Text show(Date date);
};

// The day a calendar calls so.
constexpr Date date(int year, int month, int day) {
  // Years that begin in March end with the leap day.
  const Int from_march = month > 2 ? month - 3 : month + 9;
  const Int y = month > 2 ? year : year - 1;
  const auto over = [](Int a, int b) {
    return Int::wide((a.value() - (a < Int{0} ? b - 1 : 0)) / b);
  };
  const Int leap_days = over(y, 4) - over(y, 100) + over(y, 400);
  return {y * 365 + leap_days + over(from_march * 153 + 2, 5) + day - 1 - 719'468};
}

}  // namespace rt
