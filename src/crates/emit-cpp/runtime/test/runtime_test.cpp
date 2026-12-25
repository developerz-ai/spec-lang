// The runtime's own test, built with the address and undefined behaviour sanitizers (tests/runtime.rs):
// `rt::Atomic` against a machine that copies its world, the budget, the digest's vectors, a recursive value, and how
// values are written in a program. What they do is in `lir/vectors/values.tsv` (tests/values.rs).
#include <iostream>
#include <string>

#include "rt/bytes.hpp"
#include "rt/date.hpp"
#include "rt/decimal.hpp"
#include "rt/draw_amount.hpp"
#include "rt/draw_date.hpp"
#include "rt/draw_float.hpp"
#include "rt/draw_time.hpp"
#include "rt/exact.hpp"
#include "rt/float.hpp"
#include "rt/journal.hpp"
#include "rt/memo.hpp"
#include "rt/prelude.hpp"
#include "rt/quantity.hpp"
#include "rt/random.hpp"
#include "rt/rate.hpp"
#include "rt/rounding.hpp"
#include "rt/suite.hpp"
#include "rt/time.hpp"
#include "rt/word.hpp"

namespace {

using rt::Int;

int failures = 0;

void expect(bool holds, const std::string& what) {
  if (holds) return;
  ++failures;
  std::cerr << "failed: " << what << "\n";
}

// ---- rt::Atomic ----

struct Board {
  rt::List<Int> rows;
  Int moves;
  friend std::strong_ordering operator<=>(const Board&, const Board&) = default;
  friend bool operator==(const Board&, const Board&) = default;
};

struct World {
  Int count;
  rt::List<bool> flags;
  rt::Set<Int> seen;
  rt::Map<Int, Board> boards;
  friend std::strong_ordering operator<=>(const World&, const World&) = default;
  friend bool operator==(const World&, const World&) = default;
};

class Lines {
 public:
  void add(Int n) {
    lines_.push_back(n);
  }
  const rt::List<Int>& lines() const {
    return lines_;
  }
  std::unique_ptr<Lines> clone() const {
    return std::make_unique<Lines>(*this);
  }

 private:
  rt::List<Int> lines_;
};

struct Machine : rt::Atomic {
  World world;
  std::unique_ptr<Lines> out = std::make_unique<Lines>();
};

struct Refused {};

// One write of every kind, chosen and aimed at random; one that names an absent key fails Missing.
void write(Machine& ctx, rt::Rng& rng) {
  const Int key{static_cast<int>(rng.below(4))};
  const Int n{static_cast<int>(rng.below(50))};
  const auto rows =
      rt::Place{ctx.world.boards, [key](auto& state) -> decltype(auto) { return (rt::slot(state, key).rows); }};
  switch (rng.below(16)) {
    case 0:
      return ctx.assign(ctx.world.count, n);
    case 1:
      return ctx.push(ctx.world.flags, rng.chance(1, 2));
    case 2:
      return ctx.assign(
          rt::Place{ctx.world.flags, [key](auto& state) -> decltype(auto) { return (rt::slot(state, key)); }},
          rng.chance(1, 2));
    case 3:
      return ctx.remove_at(ctx.world.flags, key);
    case 4:
      return ctx.insert(ctx.world.seen, n);
    case 5:
      return ctx.erase(ctx.world.seen, n);
    case 6:
      return ctx.put(ctx.world.boards, key, Board{{n}, Int{0}});
    case 7:
      return ctx.erase(ctx.world.boards, key);
    case 8:
      return ctx.assign(ctx.world.boards, {});
    case 9:
      return ctx.push(rows, n);
    case 10:
      return ctx.insert_at(rows, key, n);
    case 11:
      return ctx.remove_at(rows, key);
    case 12:
      return ctx.assign(
          rt::Place{ctx.world.boards, [key](auto& state) -> decltype(auto) { return (rt::slot(state, key).moves); }},
          n);
    case 13:
      return ctx.assign(rows, rt::List<Int>{n, n});
    default:
      return ctx.use(ctx.out).add(n);
  }
}

// A rule: some writes, some rules inside it whose refusal it handles, and maybe a refusal of its own.
void rule(Machine& ctx, rt::Rng& rng, int depth) {
  const World before = ctx.world;
  const rt::List<Int> lines = ctx.out->lines();
  try {
    const auto step = ctx.atomic();
    // Now and then more writes than are kept one by one.
    for (auto turns = rng.below(rng.chance(1, 20) ? 200 : 8); turns > 0; --turns) {
      if (depth < 3 && rng.chance(1, 4)) {
        rule(ctx, rng, depth + 1);
        continue;
      }
      try {
        write(ctx, rng);
      } catch (const rt::Failure&) {
        if (rng.chance(1, 10)) throw;
      }
    }
    if (rng.chance(1, 3)) throw Refused{};
  } catch (const Refused&) {
    expect(ctx.world == before && ctx.out->lines() == lines, "a refused rule leaves no trace");
    if (depth > 0 && rng.chance(1, 3)) throw;
  } catch (const rt::Failure&) {
    expect(ctx.world == before && ctx.out->lines() == lines, "a rule that fails leaves no trace");
    if (depth > 0) throw;
  }
}

void atomic_is_a_snapshot() {
  for (std::uint64_t seed = 0; seed < 400; ++seed) {
    rt::Rng rng{seed};
    Machine ctx;
    for (int i = 0; i < 30; ++i) rule(ctx, rng, 0);
    // Outside a rule a write is a write.
    const Int next = ctx.world.count + Int{1};
    ctx.assign(ctx.world.count, next);
    expect(ctx.world.count == next, "a write outside a rule stays");
  }
}

// ---- rt::budget ----

Int depth_of(Int n) {
  const rt::Call call;
  return n == Int{0} ? n : Int{1} + depth_of(n - Int{1});
}
// It has no end for any `n` below 0, which a compiler does not see.
Int endless(Int n) {
  const rt::Call call;
  return n == Int{0} ? n : Int{1} + endless(n - Int{1});
}

std::string stop_of(const std::function<void()>& work) {
  try {
    work();
  } catch (const rt::Stop& stop) {
    return stop.code;
  }
  return "";
}

void a_program_without_end_stops() {
  rt::budget::with_stack([] {
    rt::budget::refill();
    expect(depth_of(Int{29'000}) == Int{29'000}, "a deep recursion that ends gives its value");
    expect(stop_of([] { endless(Int{-1}); }) == "E-RUNTIME", "a recursion without end stops");
    expect(stop_of([] { depth_of(Int{100}); }).empty(), "the calls are given back");
    expect(stop_of([] {
      while (true) rt::tick();
    }) == "E-RUNTIME",
           "a loop without end stops");
    rt::budget::refill();
    expect(stop_of([] { rt::tick(); }).empty(), "a new machine has every turn");
  });
  expect(stop_of([] { endless(Int{-1}); }) == "E-RUNTIME", "on an ordinary stack too");
  bool passed_on = false;
  try {
    rt::budget::with_stack([] { throw Refused{}; });
  } catch (const Refused&) {
    passed_on = true;
  }
  expect(passed_on, "what the work throws reaches the caller");
}

// ---- the digest and show ----

std::string digest(const std::string& lines) {
  rt::test::Digest seen;
  seen.add(lines);
  return seen.hex();
}

void the_digest_is_the_toolchains() {
  expect(digest("") == "cbf29ce484222325", "the digest of nothing");
  expect(digest("true\n") == "8c178da7271cb65d", "the digest of one line");
  expect(digest(rt::test::line("n", Int{2}) + "fail Missing\n" + rt::test::line("board.next_no", Int{3})) ==
             "ac781f2d3272f319",
         "the digest of a run");
  expect(digest(rt::test::line("t", rt::Text{"é😀"})) == "c3246ce1a0f63f07", "the digest of text past ASCII");
}

void a_tuple_reads_back() {
  expect(rt::show(std::tuple<Int>{Int{2}}) == "(2,)", "one item keeps its comma");
  expect(rt::show(std::tuple<Int, bool>{Int{2}, true}) == "(2, true)", "two items");
}

// ---- values as a program writes them ----

using namespace rt::literals;

static_assert(19.90_dec == rt::Decimal<2>{1990} && 0.05_dec == rt::Decimal<2>{5} && 7_dec == rt::Decimal<0>{7});
static_assert(2_d == 48_h && 1_h == 60_min && 1_min == 60_s && 1_s == 1000_ms && 1_ms == 1000_us && 1_us == 1000_ns);
static_assert(rt::date(1970, 1, 1).n == Int{0} && rt::date(2024, 3, 1).n - rt::date(2024, 2, 28).n == Int{2});
static_assert(rt::date(1, 1, 1).n == Int{-719'162} && rt::date(9999, 12, 31).n == Int{2'932'896});
static_assert(rt::quantity<"USD">(1.50_dec) + rt::quantity<"USD">(0.75_dec) == rt::quantity<"USD">(2.25_dec));
// A name costs nothing.
static_assert(sizeof(rt::Quantity<rt::Decimal<2>, "USD">) == sizeof(Int) && sizeof(rt::Float) == sizeof(double));

void a_decimal_shows_every_digit() {
  expect(rt::show(0.50_dec) == "0.50" && rt::show(-0.50_dec) == "-0.50", "as many digits as its scale");
}

void bytes_are_in_order() {
  const std::vector<rt::Bytes> all{{}, {{0}}, {{0, 0}}, {{0, 255}}, {{1}}, {{127, 255}}, {{128}}, {{255}}, {{255, 0}}};
  for (std::size_t i = 0; i < all.size(); ++i) {
    for (std::size_t k = 0; k < all.size(); ++k)
      expect((all[i] <=> all[k]) == (i <=> k), "byte by byte, a prefix first");
  }
}

void words_add_up_to_an_int() {
  const rt::List<std::uint8_t> bytes{200, 100, 255};
  expect(rt::sum(bytes) == Int{555}, "a sum of words is no word");
  expect(rt::sum_by(bytes, [](std::uint8_t b) { return b; }) == Int{555}, "nor is one of what a function gives");
  expect(rt::sum(rt::List<rt::Time>{1_s, 500_ms}) == 1500_ms, "a sum of times is a time");
  expect(Int{std::numeric_limits<std::uint64_t>::max()} == 18446744073709551615_i, "the greatest word is itself");
}

void a_shift_stays_in_its_word() {
  constexpr std::int64_t lowest = std::numeric_limits<std::int64_t>::min();
  expect(rt::wrapping_shl(std::int64_t{1}, 63) == lowest && rt::wrapping_shr(lowest, 63) == -1, "it keeps the sign");
  expect(rt::wrapping_shl(std::uint8_t{255}, 7) == 128 && rt::wrapping_shr(std::uint8_t{255}, 7) == 1, "or has none");
  expect(rt::wrapping_shr(-5_i, 1, 8) == -3_i, "the same of a word kept as an Int");
  expect(stop_of([] { rt::wrapping_shl(std::uint8_t{1}, 8); }) == "E-CLAIM", "a count past the word stops");
  expect(stop_of([] { rt::wrapping_shr(1_i, -1, 8); }) == "E-CLAIM", "so does one below zero");
}

void parts_add_up_to_the_whole() {
  expect(rt::split(10, 4) == rt::List<Int>{3, 3, 2, 2}, "what is left over goes to the first");
  expect(rt::split(-10, 4) == rt::List<Int>{-3, -3, -2, -2}, "away from zero");
  expect(rt::split(1, 3) == rt::List<Int>{1, 0, 0}, "more parts than there is");
  expect(stop_of([] { rt::split(1, -1); }) == "E-CLAIM", "a number of parts is not below zero");
  expect(stop_of([] { rt::split(1, 10'000'001); }) == "E-RUNTIME", "nor past ten million");
}

void a_float_has_one_exact_value() {
  const auto half = rt::Exact::of(-1) / rt::Exact::of(2);
  expect(rt::exact(rt::Float{-0.5}) == half && rt::exact(rt::Float{0.0}) == rt::Exact{},
         "a fraction of a power of two");
  expect(rt::exact(rt::Float{0x1p-126}) * rt::Exact::of(2_i) == rt::exact(rt::Float{0x1p-125}), "the smallest");
  expect(rt::exact(rt::Float{-0x1p127}) == rt::Exact::of(Int::min()), "the lowest");
  for (const double past : {0x1p127, 0x1p-127, 5e-324, 1.7976931348623157e308}) {
    expect(stop_of([past] { rt::exact(rt::Float{past}); }) == "E-RUNTIME", "past 128 bits it stops");
  }
}

void a_clamp_has_its_ends_in_order() {
  const auto of = [](int n) {
    return rt::Exact::of(n);
  };
  expect(rt::clamp(of(5), of(1), of(3)) == of(3) && rt::clamp(of(0), of(1), of(3)) == of(1), "an amount");
  expect(rt::clamp(rt::Float{5.0}, rt::Float{1.0}, rt::Float{3.0}) == rt::Float{3.0}, "a float");
  expect(stop_of([&] { rt::clamp(of(2), of(3), of(1)); }) == "E-CLAIM", "no amount is between them");
  expect(stop_of([] { rt::clamp(rt::Float{2.0}, rt::Float{3.0}, rt::Float{1.0}); }) == "E-CLAIM", "nor a float");
}

// ---- the draws of numbers ----

// Whatever is known, what a range gives is in it, and no draw overflows.
void a_draw_stays_in_its_range() {
  using rt::test::Known;
  const Int highest = -(Int::min() + 1_i);
  const std::vector<Int> lengths{0, -1, Int::min(), highest};
  const std::vector<rt::Exact> amounts{rt::Exact::of(Int::min()), rt::Exact::of(1) / rt::Exact::of(highest)};
  const std::vector<rt::Float> floats{rt::Float{0.0}, rt::Float{-1.7976931348623157e308}, rt::Float{5e-324}};
  const Known<Int> times{lengths, lengths, {}};
  const std::vector<Int> ends{rt::first_date.n, rt::last_date.n};
  const Known<Int> days{ends, {}, ends};
  const Known<rt::Exact> decimals{amounts, {}, amounts};
  const Known<rt::Float> reals{{}, floats, floats};
  for (std::uint64_t seed = 0; seed < 2'000; ++seed) {
    rt::Rng rng{seed};
    rt::test::draw_time(rng, times);
    rt::test::draw_units(rng, decimals, 2);
    rt::test::draw_exact(rng, decimals);
    rt::test::draw_float(rng, reals);
    const rt::Time time = rt::test::draw_time(rng, times, 1_s, 2_s);
    expect(1_s <= time && time <= 2_s, "a length of time");
    expect(rt::test::draw_time(rng, times, 1_s, 1_s) == 1_s, "the only one");
    const rt::Date day = rt::test::draw_date(rng, days);
    expect(rt::first_date <= day && day <= rt::last_date, "a day of the calendar");
    const Int any = rt::test::draw_units(rng, decimals, 2, Int::min(), highest);
    const Int units = rt::test::draw_units(rng, decimals, 2, -3, 3);
    expect(any == any && -3_i <= units && units <= 3_i, "a decimal");
    const rt::Float real = rt::test::draw_float(rng, reals, rt::Float{-1.5}, rt::Float{1e300});
    expect(rt::Float{-1.5} <= real && real <= rt::Float{1e300}, "a float");
  }
}

// ---- @memo ----

void a_memo_keeps_the_results_computed_last() {
  rt::Memo<Int, Int> memo{2};
  int computed = 0;
  const auto square = [&](Int n) {
    return memo.of(n, [&] {
      ++computed;
      return n * n;
    });
  };
  expect(square(1) == Int{1} && square(2) == Int{4} && square(1) == Int{1} && computed == 2, "a kept result is found");
  expect(square(3) == Int{9} && square(2) == Int{4} && computed == 3, "the one computed before the last is kept");
  expect(square(1) == Int{1} && computed == 4, "the oldest is gone");
  try {
    memo.of(5, []() -> Int { return rt::fail("No"); });
  } catch (const rt::Failure&) {
  }
  expect(square(5) == Int{25}, "a failure is computed again");
}

// ---- the journal of a run ----

struct Entry {
  struct Began {
    Int at;
  };
  std::variant<Began> alt;
};

void an_entry_of_a_journal_is_one_of_the_program() {
  const auto refused = [](const rt::Data&) -> rt::Failure {
    return rt::Failure{"Lost"};
  };
  const auto entry = [&](std::size_t variant) {
    return rt::journal::read<Entry>(rt::Data::fields(variant, {rt::to_data(Int{3})}), refused);
  };
  expect(std::get<0>(entry(0).alt).at == Int{3}, "an entry reads back");
  expect(stop_of([&] { entry(1); }) == "E-TYPE-MISMATCH", "one that the program does not have stops");
}

}  // namespace

int main() {
  atomic_is_a_snapshot();
  a_program_without_end_stops();
  the_digest_is_the_toolchains();
  a_tuple_reads_back();
  a_decimal_shows_every_digit();
  bytes_are_in_order();
  words_add_up_to_an_int();
  a_shift_stays_in_its_word();
  parts_add_up_to_the_whole();
  a_float_has_one_exact_value();
  a_clamp_has_its_ends_in_order();
  a_draw_stays_in_its_range();
  a_memo_keeps_the_results_computed_last();
  an_entry_of_a_journal_is_one_of_the_program();
  return failures == 0 ? 0 : 1;
}
