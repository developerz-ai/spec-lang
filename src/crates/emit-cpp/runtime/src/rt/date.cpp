#include "rt/date.hpp"

namespace rt {

namespace {
Text padded(Int n, std::size_t width) {
  Text digits = to_string(n);
  if (digits.size() < width) digits.insert(0, width - digits.size(), '0');
  return digits;
}
}  // namespace

Text show(Date date) {
  // Years that begin in March end with the leap day; 400 of them have 146,097 days, and one began on 0000-03-01.
  // std::chrono's calendar has the same rule for years of 16 bits; a Date has every year.
  constexpr int128 era_days = 146'097;
  const int128 days = date.n.value() + 719'468;
  const int128 era = (days >= 0 ? days : days - (era_days - 1)) / era_days;
  const int128 of_era = days - era * era_days;
  const int128 year = (of_era - of_era / 1'460 + of_era / 36'524 - of_era / 146'096) / 365;
  const int128 of_year = of_era - (365 * year + year / 4 - year / 100);
  const int128 from_march = (5 * of_year + 2) / 153;
  const int128 day = of_year - (153 * from_march + 2) / 5 + 1;
  const int128 month = from_march < 10 ? from_march + 3 : from_march - 9;
  return "date\"" + padded(Int::wide(era * 400 + year + (month <= 2 ? 1 : 0)), 4) + "-" + padded(Int::wide(month), 2) +
         "-" + padded(Int::wide(day), 2) + "\"";
}

}  // namespace rt
