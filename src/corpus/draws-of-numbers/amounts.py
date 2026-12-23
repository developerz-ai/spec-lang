#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 amounts.py digests > digests.tsv     the digest of every check at the default settings
    python3 amounts.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import math
import sys
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import LEAST_INT, MOST_INT, Alias, Int, List, Map, Mentions, Range, Record, Type

ODD = [math.nan, math.inf, -math.inf, 5e-324, 1.7976931348623157e308, 9007199254740992.0]


def fits(x):
    return LEAST_INT <= x.numerator <= MOST_INT and x.denominator <= MOST_INT


def magnitude(rng):
    top = 1 << rng.below(63)
    n = rng.between(top, 2 * top - 1)
    return -n if rng.chance(1, 4) else n


def near_amount(d, step):
    n = d.known("amount")
    if n is None:
        return None
    way = d.rng.below(8)
    if way == 0:
        n -= d.known("amount")
    elif way == 1:
        n *= d.rng.between(2, 50)
    elif way == 5:
        n -= step
    elif way > 5:
        n += step
    return n if fits(n) else None


class Fixed(Type):
    """`Decimal[s]`, or a `Money`."""

    repeats = True
    count = "amount"

    def __init__(self, scale, currency=""):
        self.scale, self.currency = scale, currency

    def few(self, d):
        n = d.rng.between(1, 100)
        return n * 10 ** min(self.scale, 30) if d.rng.chance(1, 2) else n

    def near(self, d):
        """In units of the last digit."""
        n = near_amount(d, Fraction(1, 10**self.scale))
        units = None if n is None else math.floor(n * 10**self.scale)
        return units if units is not None and LEAST_INT <= units <= MOST_INT else None

    def units(self, d):
        way = d.rng.below(16)
        if way < 2:
            return 0
        if way < 9:
            near = self.near(d)
            return self.few(d) if near is None else near
        if way < 13:
            return self.few(d)
        return -self.few(d) if way == 13 else magnitude(d.rng)

    def fresh(self, d):
        return Fraction(self.units(d), 10**self.scale)

    def show(self, v):
        units = abs(v) * 10**self.scale
        digits = str(units.numerator).rjust(self.scale + 1, "0")
        at = len(digits) - self.scale
        return ("-" if v < 0 else "") + digits[:at] + ("." + digits[at:] if self.scale else "") + self.currency


class Between(Fixed):
    """`lo..=hi` between two amounts of money."""

    def __init__(self, lo, hi, scale, currency):
        super().__init__(scale, currency)
        self.lo, self.hi = lo * 10**scale, hi * 10**scale

    def units(self, d):
        lo, hi, rng = self.lo, self.hi, d.rng
        way = rng.below(16)
        if way < 3:
            n = rng.pick([lo, hi, lo + 1, hi - 1])
        elif way < 7:
            n = self.near(d)
        elif way < 10:
            top = 1 << rng.below(min(max((hi - lo).bit_length(), 1), 126))
            away = rng.between(top, 2 * top - 1)
            n = hi - away if hi <= 0 else max(lo, 0) + away
        else:
            n = rng.between(lo, hi)
        return n if n is not None and lo <= n <= hi else rng.between(lo, hi)


class Exact(Type):
    """`Decimal`: a fraction."""

    repeats = True
    count = "amount"

    def fresh(self, d):
        rng = d.rng
        way = rng.below(16)

        def few():
            n = rng.between(1, 100)
            return Fraction(n, 10 ** rng.below(4))

        if way < 2:
            return Fraction(0)
        if way < 9:
            near = near_amount(d, Fraction(1, 100))
            return few() if near is None else near
        if way < 13:
            return few() if way < 12 else -few()
        n = rng.between(-20, 20) if way < 15 else magnitude(rng)
        return Fraction(n, rng.between(1, 12) if way < 15 else 10 ** rng.below(4))

    def show(self, v):
        left, places = v.denominator, 0
        for prime in [2, 5]:
            n = 0
            while left % prime == 0:
                left, n = left // prime, n + 1
            places = max(places, n)
        return Fixed(places).show(v) if left == 1 else f"{v.numerator}/{v.denominator}"


class Word(Range):
    """Every number of so many bits."""

    def __init__(self, bits, signed):
        self.name = f"{'i' if signed else 'u'}{bits}"
        least = -(1 << bits - 1) if signed else 0
        super().__init__(least, least + (1 << bits) - 1)

    def show(self, v):
        return f"{v}{self.name}"


def clean(x):
    """One zero."""
    return x + 0.0 if x != 0 else 0.0


class Float(Type):
    repeats = True
    count = "float"

    def part(self, rng):
        n = float(rng.between(-1000, 1000))
        return n / float(10 ** rng.below(4))

    def near(self, d):
        x = d.known("float")
        if x is None:
            return None
        way = d.rng.below(8)
        if way == 0:
            return x - d.known("float")
        if way == 1:
            return x * float(d.rng.between(2, 50))
        if way < 5:
            return x
        return [math.nextafter(x, -math.inf), math.nextafter(x, math.inf), x + 1.0][way - 5]

    def fresh(self, d):
        rng = d.rng
        way = rng.below(16)
        if way == 0:
            return 0.0
        if way == 1:
            return rng.pick(ODD)
        if way < 4:
            return clean(float(rng.between(-10, 10)))
        if way < 9:
            near = self.near(d)
            return clean(self.part(rng) if near is None else near)
        if way < 13:
            return clean(self.part(rng))
        if way == 13:
            n = float(rng.between(-1000, 1000))
            return clean(n / float(2 ** rng.below(11)))
        digits = rng.between(1 << 52, (1 << 53) - 1)
        size = math.ldexp(digits, rng.between(-80, 20))
        return -size if rng.chance(1, 2) else size

    def show(self, x):
        if not math.isfinite(x):
            return repr(x)
        if x == 0:
            return "0.0"
        mantissa, _, exponent = repr(abs(x)).partition("e")
        whole, _, part = mantissa.partition(".")
        digits, power = whole + part, len(whole) - 1 + int(exponent or 0)
        power -= len(digits) - len(digits.lstrip("0"))
        digits = digits.strip("0")
        if not -6 <= power <= 20:
            out = digits[0] + ("." + digits[1:] if digits[1:] else "") + f"e{power}"
        elif power < 0:
            out = "0." + "0" * (-power - 1) + digits
        else:
            digits = digits.ljust(power + 1, "0")
            out = digits[: power + 1] + "." + (digits[power + 1 :] or "0")
        return ("-" if x < 0 else "") + out


class Interval(Float):
    """`lo..=hi`, or `lo..<hi`, between two floats."""

    def __init__(self, lo, hi, inclusive=True):
        self.lo, self.hi = lo, hi if inclusive else math.nextafter(hi, -math.inf)

    def inside(self, _):
        return []

    def within(self, rng):
        share = float(rng.between(0, 1000)) / 1000.0
        return min(self.lo + (self.hi - self.lo) * share, self.hi)

    def fresh(self, d):
        lo, hi = self.lo, self.hi
        way = d.rng.below(16)
        if way < 3:
            x = d.rng.pick([lo, hi, math.nextafter(lo, math.inf), math.nextafter(hi, -math.inf)])
        elif way < 7:
            x = self.near(d)
        else:
            x = self.within(d.rng)
        return clean(x if x is not None and lo <= x <= hi else self.within(d.rng))


class Of(Mentions):
    """The mentioned fractions, then the whole numbers, are amounts and floats too. What is not finite is near nothing."""

    def __init__(self, ints, decimals, consts=()):
        super().__init__(ints, consts=consts)
        amounts = sorted({Fraction(x) for x in decimals}) + [Fraction(n) for n in self.ints]
        self.counts |= {"amount": amounts, "float": [float(x) for x in amounts]}


class Finite(vectors.Draw):
    def known(self, count):
        if count != "float":
            return super().known(count)
        first = [0, 0, 1, 2][self.rng.below(4)]
        for source in [first, (first + 1) % 3, (first + 2) % 3]:
            values = self.sees(self.places) if source == 1 else self.before()
            there = [v for t, v in values if getattr(t, "count", None) == "float" and math.isfinite(v)]
            floats = self.mentions.counts["float"] if source == 0 else there
            if floats:
                return self.rng.pick(floats)
        return None


vectors.Draw = Finite

INT, FLOAT, EXACT = Int(), Float(), Exact()
USD, JPY, BHD = Fixed(2, "USD"), Fixed(0, "JPY"), Fixed(3, "BHD")
CENTS, WHOLES, MICROS, RATE = Fixed(2), Fixed(0), Fixed(6), Fixed(4)
PRICE = Alias(Between(0, 500, 2, "USD"))
SHARE = Alias(Interval(0.0, 1.0))
ANGLE = Alias(Interval(-180.0, 180.0, inclusive=False))
LINE = Record("Line", ("price", USD), ("rate", RATE), ("share", SHARE), ("count", Range(1, 99)))

OF_LINE, OF_SHARE, OF_PRICE = {1, 99}, {0, 1}, {0, 500}
START = {0, 1, Fraction(1, 2)}

vectors.MODULE = "draws"
vectors.STATES = [
    ("balance", USD, Fraction(0)),
    ("rate", EXACT, Fraction(1)),
    ("load", FLOAT, 0.5),
    ("lines", List(LINE), ()),
]
vectors.INITIAL = (Fraction(0), Fraction(1), 0.5, ())
vectors.RULES = {"charge": [("by", USD), ("at", EXACT), ("to", FLOAT), ("line", LINE)]}
vectors.UNDER = []
vectors.PROPERTIES = {
    "amounts": ([("a", USD), ("b", USD), ("c", PRICE), ("d", JPY), ("e", BHD)], Of((), OF_PRICE)),
    "decimals": (
        [("a", CENTS), ("b", CENTS), ("c", WHOLES), ("d", MICROS), ("e", EXACT), ("f", EXACT)],
        Of((), ()),
    ),
    "floats": (
        [("a", FLOAT), ("b", FLOAT), ("c", SHARE), ("d", ANGLE), ("e", SHARE)],
        Of((), OF_SHARE | {-180, 180}),
    ),
    "lines_of_an_order": (
        [("a", LINE), ("b", LINE), ("xs", List(LINE)), ("m", Map(CENTS, USD))],
        Of(OF_LINE, OF_SHARE),
    ),
    "near_a_limit": (
        [("a", USD), ("r", RATE), ("e", EXACT), ("x", FLOAT), ("n", INT)],
        Of(
            {4711},
            {Fraction(s) for s in ["99.99", "0.19", "0.125", "-0.125", "2.50", "36.6"]},
            consts=[(USD, Fraction("2.50")), (RATE, Fraction("0.19"))],
        ),
    ),
}
vectors.PROPERTIES["words"] = (
    [("a", Word(8, False)), ("b", Word(8, True)), ("c", Word(32, False)), ("d", Word(64, True)), ("e", Word(64, False))]
    + [("n", INT)],
    Of({200, 100, -100, 70_000, 9}, ()),
)
vectors.LAWS = {
    "of_what_is_charged": (
        ["charge"],
        [("other", USD), ("share", SHARE), ("e", EXACT), ("x", FLOAT)],
        Of(OF_LINE, OF_SHARE | START | {Fraction("12.34")}),
    ),
}


def call(rule, w, a):
    return (a[0], a[1], a[2], (*w[3], a[3])), "Ok(())"


vectors.call = call

if __name__ == "__main__":
    vectors.main()
