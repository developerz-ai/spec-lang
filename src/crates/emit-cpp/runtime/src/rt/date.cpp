#include "rt/date.hpp"

#include <algorithm>

namespace rt {

namespace {
Text padded(Int n, std::size_t width) {
  Text digits = to_string(n);
  if (digits.size() < width) digits.insert(0, width - digits.size(), '0');
  return digits;
}

struct Civil {
  Int year, month, day;
};

Civil civil(Date date) {
  // Years that begin in March end with the leap day; 400 of them have 146,097 days, and one began on 0000-03-01.
  // std::chrono's calendar has the same rule for years of 16 bits; a Date has every year.
  constexpr int128 era_days = 146'097;
  const int128 days = date.n.value() + 719'468;
  const int128 era = (days >= 0 ? days : days - (era_days - 1)) / era_days;
  const int128 of_era = days - era * era_days;
  const int128 year = (of_era - of_era / 1'460 + of_era / 36'524 - of_era / 146'096) / 365;
  const int128 of_year = of_era - (365 * year + year / 4 - year / 100);
  const int128 from_march = (5 * of_year + 2) / 153;
  const int128 month = from_march < 10 ? from_march + 3 : from_march - 9;
  return {Int::wide(era * 400 + year + (month <= 2 ? 1 : 0)), Int::wide(month),
          Int::wide(of_year - (153 * from_march + 2) / 5 + 1)};
}
}  // namespace

Text show(Date date) {
  return "date\"" + written(date) + "\"";
}

Text written(Date date) {
  const Civil of = civil(date);
  return padded(of.year, 4) + "-" + padded(of.month, 2) + "-" + padded(of.day, 2);
}

std::optional<Date> read_date(std::string_view text) {
  constexpr std::string_view form = "0000-00-00";
  const auto fits = [](char c, char of) {
    return of == '-' ? c == '-' : c >= '0' && c <= '9';
  };
  if (text.size() != form.size() || !std::ranges::equal(text, form, fits)) return std::nullopt;
  const auto number = [&](std::size_t at, std::size_t size) {
    int n = 0;
    for (const char c : text.substr(at, size)) n = n * 10 + (c - '0');
    return n;
  };
  const Date read = date(number(0, 4), number(5, 2), number(8, 2));
  const bool is_day = first_date <= read && read <= last_date && written(read) == text;
  return is_day ? std::optional{read} : std::nullopt;
}

Int year(Date date) {
  return civil(date).year;
}

Int month(Date date) {
  return civil(date).month;
}

Int day(Date date) {
  return civil(date).day;
}

Int weekday(Date date) {
  // 1970-01-01 was a Thursday.
  const int128 since = (date.n.value() + 3) % 7;
  return Int::wide((since < 0 ? since + 7 : since) + 1);
}

}  // namespace rt
