// A day of the calendar.
#ifndef RT_DATE_HPP
#define RT_DATE_HPP

#include <optional>
#include <string_view>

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

// `2026-11-24`.
Text written(Date date);
// The day of it, when the calendar has it.
std::optional<Date> read_date(std::string_view text);

Int year(Date date);
Int month(Date date);
Int day(Date date);
// 1 for Monday to 7 for Sunday.
Int weekday(Date date);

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

// The days a literal can write.
inline constexpr Date first_date = date(1, 1, 1);
inline constexpr Date last_date = date(9999, 12, 31);

// The day so many days after 1970-01-01; one that the calendar does not have stops E-CLAIM.
inline Date to_date(Int days) {
  claim(first_date.n <= days && days <= last_date.n, "a Date");
  return {days};
}

}  // namespace rt

#endif  // RT_DATE_HPP
