#!/usr/bin/env python3
"""Writes `values.tsv`: what the primitives on numbers and bytes give, and how values are written as text.

From the text of `README.md` ("Primitives") and `docs/idea/28-standard-library.md`, by definition on whole numbers of
any size: nothing here comes from the toolchain. Run it without arguments; a second run changes nothing.

    python3 values.py
"""
import calendar
import datetime
import json
import math
import pathlib
import random
import struct
from fractions import Fraction

HERE = pathlib.Path(__file__).parent
LEAST, MOST = -(2**127), 2**127 - 1
ROUNDINGS = ["floor", "ceil", "trunc", "away", "half_even", "half_away"]
LINES = []


class Stop(Exception):
    """The operation has no answer: `fail NAME` or `stop CODE`."""


# ---- how a value stands in the file ----


def bits(x):
    """The one NaN, no negative zero."""
    if math.isnan(x):
        return "7ff8000000000000"
    return struct.pack(">d", x + 0.0 if x else 0.0).hex()


def written(v):
    if v is None:
        return "none"
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, Fraction):
        return f"{v.numerator}/{v.denominator}"
    if isinstance(v, float):
        return bits(v)
    if isinstance(v, bytes):
        return "0x" + v.hex()
    if isinstance(v, (list, tuple)):
        return "[" + ",".join(map(written, v)) + "]"
    if isinstance(v, Raw):
        return v
    return json.dumps(v, ensure_ascii=False)


class Raw(str):
    """Written as it is: the name of a rounding or of a type, the bits of a Float nobody would write."""


def line(name, *args, gives):
    try:
        result = written(gives())
    except Stop as end:
        result = str(end)
    LINES.append("\t".join([name, *map(written, args), result]))


# ---- by definition ----


def whole(n):
    if not LEAST <= n <= MOST:
        raise Stop("stop E-RUNTIME")
    return n


def exact(x):
    whole(x.numerator)
    whole(x.denominator)
    return x


def rounded(x, how):
    """The Fraction `x` as a whole number."""
    down = x.numerator // x.denominator
    rest = x - down
    if rest == 0:
        return down
    near = {"floor": down, "ceil": down + 1, "trunc": down if x > 0 else down + 1, "away": down + 1 if x > 0 else down}
    if how in near:
        return near[how]
    if rest != Fraction(1, 2):
        return down if rest < Fraction(1, 2) else down + 1
    return down + down % 2 if how == "half_even" else near["away"]


def nearest(x):
    """The binary64 nearest to the Fraction `x`, a half to the even one."""
    if x == 0:
        return 0.0
    size, up = abs(x), 0
    while size >= 2**53:
        size, up = size / 2, up + 1
    while size < 2**52 and up > -1074:
        size, up = size * 2, up - 1
    count = rounded(size, "half_even")
    try:
        value = math.ldexp(count, up)
    except OverflowError:
        value = math.inf
    return value if x > 0 else -value


def digits(x):
    """The fewest digits of a decimal that reads as `x`, the nearest of those, the even one of two: `(count, power)`."""
    size = Fraction(x)
    top = 0
    while Fraction(10) ** top <= size:
        top += 1
    while Fraction(10) ** (top - 1) > size:
        top -= 1
    for places in range(1, 18):
        unit = Fraction(10) ** (top - places)
        down = size.numerator * unit.denominator // (size.denominator * unit.numerator)
        good = [n for n in (down, down + 1) if n and nearest(n * unit) == x]
        if good:
            best = min(good, key=lambda n: (abs(n * unit - size), n % 2))
            power = top - places
            while best % 10 == 0:
                best, power = best // 10, power + 1
            return str(best), power
    raise AssertionError(x)


def float_text(x):
    if math.isnan(x):
        return "nan"
    if x < 0:
        return "-" + float_text(-x)
    if math.isinf(x):
        return "inf"
    if x == 0:
        return "0.0"
    ds, power = digits(x)
    e = len(ds) - 1 + power
    if not -6 <= e <= 20:
        return ds[0] + ("." + ds[1:] if len(ds) > 1 else "") + f"e{e}"
    if e < 0:
        return "0." + "0" * (-e - 1) + ds
    ds = ds.ljust(e + 1, "0")
    return ds[: e + 1] + "." + (ds[e + 1:] or "0")


def decimal_text(n, scale):
    sign, ds = "-" if n < 0 else "", str(abs(n)).rjust(scale + 1, "0")
    return sign + (ds[:-scale] + "." + ds[-scale:] if scale else ds)


def exact_text(x):
    """`(text, whether it ends)`."""
    rest, scale = x.denominator, 0
    while rest % 10 == 0:
        rest //= 10
    while rest % 2 == 0:
        rest //= 2
    while rest % 5 == 0:
        rest //= 5
    if rest != 1:
        return f"{x.numerator}/{x.denominator}", False
    while (x * 10**scale).denominator != 1:
        scale += 1
    return decimal_text(int(x * 10**scale), scale), True


def time_text(n):
    if n == 0:
        return "0s"
    units = [("d", 86400 * 10**9), ("h", 3600 * 10**9), ("min", 60 * 10**9), ("s", 10**9), ("ms", 10**6), ("us", 1000)]
    for name, size in units:
        if n % size == 0:
            return f"{n // size}{name}"
    return f"{n}ns"


def quoted(text):
    out = ""
    for c in text:
        if c in '"\\{':
            out += "\\" + c
        elif c in "\n\t":
            out += {"\n": "\\n", "\t": "\\t"}[c]
        else:
            out += c
    return f'"{out}"'


def bytes_text(b):
    known = {0x22: '\\"', 0x5C: "\\\\", 0x0A: "\\n", 0x09: "\\t"}
    return 'b"' + "".join(known.get(x) or (chr(x) if 32 <= x < 127 else f"\\x{x:02x}") for x in b) + '"'


# ---- whole numbers ----

random.seed(20261222)


def drawn(most=127):
    """A whole number of any size, either sign."""
    n = random.getrandbits(random.randrange(1, most + 1))
    return n if random.getrandbits(1) else -n


EDGES = [0, 1, -1, 2, -2, 7, -7, 10**38, MOST, MOST - 1, LEAST, LEAST + 1]


def div_round(a, b, how):
    if b == 0:
        raise Stop("fail DivByZero")
    return whole(rounded(Fraction(a, b), how))


pairs = [(5, 2), (-5, 2), (5, -2), (-5, -2), (7, 2), (-7, 2), (1, 2), (-1, 2), (9, 4), (-9, 4), (11, 4), (-11, 4),
         (6, 3), (0, -7), (1, 0), (0, 0), (MOST, 2), (LEAST, 2), (LEAST, -1), (LEAST, 1), (LEAST, LEAST), (1, LEAST),
         (-1, LEAST), (MOST, LEAST), (LEAST, MOST), (2**126, LEAST), (MOST, 3)]
pairs += [(drawn(), drawn(64)) for _ in range(12)]
for a, b in pairs:
    for how in ROUNDINGS:
        line("int.div_round", a, b, Raw(how), gives=lambda: div_round(a, b, how))


def wrap(n, width, signed):
    n %= 2**width
    return n - 2**width if signed and n >= 2 ** (width - 1) else n


def wrap_pow(a, n, width, signed):
    if n < 0:
        raise Stop("stop E-CLAIM")
    return wrap(pow(a, n, 2**width), width, signed)


WORDS = [(w, s) for w in (8, 16, 32, 64) for s in (False, True)]
for width, signed in WORDS:
    half, full = 2 ** (width - 1), 2**width
    for n in [0, -1, half - 1, half, -half, -half - 1, full - 1, full, full + 44, MOST, LEAST, drawn(), drawn()]:
        line("int.wrap", n, width, signed, gives=lambda: wrap(n, width, signed))
    low, high = (-half, half - 1) if signed else (0, full - 1)
    for a, b in [(high, high), (low, high), (low, low), (3, 5), (high, 2), (random.randint(low, high), high)]:
        line("int.wrap_mul", a, b, width, signed, gives=lambda: wrap(a * b, width, signed))
    for a, n in [(0, 0), (3, 5), (high, 2), (3, 1000), (high, 2**64 + 1), (2, width), (2, -1), (low, 3), (5, MOST)]:
        line("int.wrap_pow", a, n, width, signed, gives=lambda: wrap_pow(a, n, width, signed))
    if not signed:
        for n in [0, 1, 2, 12, half, full - 1, full - 2, random.randrange(full), -1, -half, full + 1]:
            pattern = format(n % full, f"0{width}b")
            line("int.trailing_zeros", n, width, gives=lambda: width - len(pattern.rstrip("0")) if n else width)
            line("int.leading_zeros", n, width, gives=lambda: width - len(pattern.lstrip("0")))
            line("int.count_ones", n, width, gives=lambda: pattern.count("1"))

# ---- fractions ----

for n, scale in [(0, 2), (1990, 2), (-1990, 2), (7, 0), (MOST, 0), (LEAST, 0), (LEAST, 1), (1, 38), (10**38, 38),
                 (-5, 3), (2**100, 30)]:
    line("exact.of", n, scale, gives=lambda: exact(Fraction(n, 10**scale)))

F = Fraction
exacts = [(F(1, 3), F(1, 6)), (F(1, 3), F(-1, 3)), (F(-7, 2), F(9, 4)), (F(0), F(5, 7)), (F(MOST), F(1)),
          (F(LEAST), F(-1)), (F(LEAST), F(1)), (F(MOST, 2), F(MOST, 2)), (F(1, MOST), F(1, MOST)),
          (F(1, MOST), F(-1, MOST)), (F(MOST, 3), F(3, MOST)), (F(2**126, 3**20), F(3**20, 2**126)),
          (F(1, 2**126), F(1, 2**126)), (F(3, 2**126), F(-1, 2**126)), (F(10**30, 7), F(7, 10**30)),
          (F(2**100, 3**50), F(3**49, 2**99)), (F(LEAST), F(1, LEAST + 1)), (F(1, 3**70), F(1, 5**40)),
          (F(1075, 1000), F(1990, 100))]
exacts += [(F(drawn(60), abs(drawn(50)) + 1), F(drawn(60), abs(drawn(50)) + 1)) for _ in range(12)]
exacts += [(F(drawn(), abs(drawn()) + 1), F(drawn(), abs(drawn()) + 1)) for _ in range(12)]


def quotient(a, b):
    if b == 0:
        raise Stop("fail DivByZero")
    return exact(a / b)


for a, b in exacts:
    line("exact.add", a, b, gives=lambda: exact(a + b))
    line("exact.sub", a, b, gives=lambda: exact(a - b))
    line("exact.mul", a, b, gives=lambda: exact(a * b))
    line("exact.div", a, b, gives=lambda: quotient(a, b))
    line("exact.lt", a, b, gives=lambda: a < b)
    line("exact.le", b, a, gives=lambda: b <= a)
    line("exact.min", a, b, gives=lambda: min(a, b))
    line("exact.max", a, b, gives=lambda: max(a, b))
line("exact.div", F(5, 7), F(0), gives=lambda: quotient(F(5, 7), F(0)))
line("exact.gt", F(1, 3), F(1, 3), gives=lambda: False)
line("exact.ge", F(1, 3), F(1, 3), gives=lambda: True)
for x in [F(0), F(1, 3), F(-1, 3), F(MOST, 2), F(LEAST), F(LEAST, 3)]:
    line("exact.neg", x, gives=lambda: exact(-x))
    line("exact.abs", x, gives=lambda: exact(abs(x)))


def power(x, n):
    if n < 0:
        raise Stop("stop E-CLAIM")
    if n > 1000 and abs(x) not in (0, 1):
        raise Stop("stop E-RUNTIME")
    return exact(x ** (n if n <= 1000 else 1000 + n % 2))


for x, n in [(F(2, 3), 0), (F(0), 0), (F(2, 3), 1), (F(-2, 3), 3), (F(3, 2), 80), (F(3, 2), 81), (F(-2), 127),
             (F(2), 127), (F(1, 2), 126), (F(1, 2), 127), (F(1), MOST), (F(-1), MOST), (F(0), MOST), (F(2), MOST),
             (F(2, 3), -1), (F(-1), MOST - 1), (F(-1), 2)]:
    line("exact.pow", x, n, gives=lambda: power(x, n))
for x, scale in [(F(1, 2), 0), (F(-1, 2), 0), (F(3, 2), 0), (F(5, 2), 0), (F(1, 3), 2), (F(-1, 3), 2), (F(2, 3), 4),
                 (F(1005, 1000), 2), (F(-1015, 1000), 2), (F(MOST), 0), (F(MOST), 1), (F(LEAST, 3), 0),
                 (F(LEAST, 10), 1), (F(1, MOST), 38), (F(MOST, 10**38), 38), (F(21392500, 1000000), 2)]:
    for how in ROUNDINGS:
        line("exact.round", x, scale, Raw(how), gives=lambda: whole(rounded(x * 10**scale, how)))
for xs in [[], [F(1, 3)], [F(1, 3), F(1, 3), F(1, 3)], [F(1, 2), F(-1, 3), F(7, 5)]]:
    line("exact.sum", xs, gives=lambda: exact(sum(xs, F(0))))

# ---- binary64 ----


def of_bits(text):
    return struct.unpack(">d", bytes.fromhex(text))[0]


INF, NAN = math.inf, math.nan
TINY, SMALLEST, HUGE = 2.0**-1074, 2.0**-1022, of_bits("7fefffffffffffff")


def ratio(a, b):
    if b == 0:
        return NAN if a == 0 else math.copysign(INF, a)
    return nearest(Fraction(a, b))


for a, b in [(1, 3), (-1, 3), (1, 10), (2**54 + 1, 1), (2**54 + 2, 1), (2**54 + 3, 1), (2**54 + 6, 1), (-(2**54) - 2, 1),
             (2**53 + 1, 1), (2**53 + 1, 2), (1, 0), (-1, 0), (0, 0), (0, -5), (MOST, 1), (LEAST, 1), (1, MOST),
             (1, LEAST), (MOST, LEAST), (LEAST, LEAST), (2**54 + 1, 2**54), (2**127 - 2**73, 1), (2**127 - 2**73 - 1, 1),
             # A half, and a little more or less than one.
             ((2**53 + 1) * 2**70 + 1, 2**70), ((2**53 + 1) * 2**70 - 1, 2**70), ((2**53 + 1) * 2**70, 2**70),
             (-(2**53 + 3) * 2**70 - 1, 2**70), (-(2**53 + 3) * 2**70 + 1, 2**70), (600 * 10**9, 90 * 10**9)] + [(drawn(), drawn()) for _ in range(20)]:
    line("float.ratio", a, b, gives=lambda: ratio(a, b))


def exact_or(op, a, b):
    """`op` on finite numbers by definition, the nearest to the exact answer; the infinities and NaN by the standard."""
    if math.isfinite(a) and math.isfinite(b):
        return nearest(op(Fraction(a), Fraction(b)))
    return op(a, b)


def quotient_of(a, b):
    if math.isnan(a) or math.isnan(b) or a == b == 0 or math.isinf(a) and math.isinf(b):
        return NAN
    if b == 0:
        return math.copysign(INF, a)
    if math.isinf(a):
        return a if b > 0 else -a
    return 0.0 if math.isinf(b) else nearest(Fraction(a) / Fraction(b))


RANK = [("lt", lambda a, b: a < b), ("le", lambda a, b: a <= b), ("gt", lambda a, b: a > b), ("ge", lambda a, b: a >= b)]


def rank(x):
    """A key of the order: one NaN, last, and one zero."""
    return (1, 0.0) if math.isnan(x) else (0, x)


floats = [(0.1, 0.2), (1.0, 3.0), (-1.5, 1.5), (HUGE, HUGE), (HUGE, 2.0**970), (TINY, TINY), (TINY, 0.5), (TINY, 1.5),
          (SMALLEST, TINY), (1.0, 0.0), (-1.0, 0.0), (0.0, 0.0), (INF, 1.0), (INF, -INF), (INF, INF), (-INF, 2.0),
          (NAN, 1.0), (1.0, NAN), (NAN, NAN), (NAN, INF), (0.0, INF), (1.0, INF), (0.0, -3.0), (1e16, 1.0),
          (9007199254740992.0, 1.0)]
floats += [(of_bits(f"{random.getrandbits(64):016x}"), of_bits(f"{random.getrandbits(64):016x}")) for _ in range(15)]
for a, b in floats:
    line("float.add", a, b, gives=lambda: exact_or(lambda x, y: x + y, a, b))
    line("float.sub", a, b, gives=lambda: exact_or(lambda x, y: x - y, a, b))
    line("float.mul", a, b, gives=lambda: exact_or(lambda x, y: x * y, a, b))
    line("float.div", a, b, gives=lambda: quotient_of(a, b))
    line("float.min", a, b, gives=lambda: min(a, b, key=rank))
    line("float.max", a, b, gives=lambda: max(a, b, key=rank))
    line("eq", a, b, gives=lambda: rank(a) == rank(b))
    for name, holds in RANK:
        line(f"float.{name}", a, b, gives=lambda: holds(rank(a), rank(b)))
# Operands as only their bits say them: a Float made of them has one zero and one NaN.
ZERO, ODD_NAN = Raw("8000000000000000"), Raw("fff0000000000001")
line("eq", ZERO, 0.0, gives=lambda: True)
line("eq", ODD_NAN, NAN, gives=lambda: True)
line("float.lt", ZERO, 0.0, gives=lambda: False)
line("float.div", 1.0, ZERO, gives=lambda: INF)
line("float.lt", INF, ODD_NAN, gives=lambda: True)
line("float.min", 0.0, ZERO, gives=lambda: 0.0)

SINGLE = [0.0, 1.0, -1.0, 2.0, 0.25, 1e300, 1e-300, TINY, 3 * TINY, SMALLEST, HUGE, INF, -INF, NAN, -2.0, 1e22,
          of_bits("000fffffffffffff"), 1.0000000000000002]


def root(x):
    if math.isnan(x) or x < 0:
        return NAN
    if x == 0 or math.isinf(x):
        return x
    # The root of the exact value with 200 bits to spare, then the nearest: never on a tie, for no root lies on one.
    size, up = Fraction(x), 1200
    down = math.isqrt(size.numerator * 4**up // size.denominator)
    return nearest(Fraction(2 * down + 1, 2 ** (up + 1)) if down * down * size.denominator != size.numerator * 4**up
                   else Fraction(down, 2**up))


for x in SINGLE:
    line("float.neg", x, gives=lambda: -x)
    line("float.abs", x, gives=lambda: abs(x))
    line("float.sqrt", x, gives=lambda: root(x))


def repeated(x, n):
    if n < 0:
        raise Stop("stop E-CLAIM")
    r = 1.0
    for _ in range(n):
        r = exact_or(lambda a, b: a * b, r, x)
    return r


for x, n in [(1.1, 0), (1.1, 1), (1.1, 10), (0.1, 7), (-3.0, 5), (NAN, 0), (INF, 2), (1e200, 2), (0.5, 40), (2.0, -1)]:
    line("float.pow", x, n, gives=lambda: repeated(x, n))


def float_round(x, how):
    if not math.isfinite(x):
        raise Stop("fail NotFinite")
    return whole(rounded(Fraction(x), how))


for x in [0.0, 0.5, -0.5, 1.5, -1.5, 2.5, 0.49999999999999994, 4503599627370495.5, 2.0**53 - 1, 2.0**53, 2.0**53 + 2,
          -(2.0**53) - 2, 1e30, 1e39, 2.0**127, -(2.0**127), TINY, -TINY, 1e-300, INF, -INF, NAN]:
    for how in ROUNDINGS:
        line("float.round", x, Raw(how), gives=lambda: float_round(x, how))


def tree(xs):
    if len(xs) < 2:
        return xs[0] if xs else 0.0
    first = 1
    while first * 2 < len(xs):
        first *= 2
    return exact_or(lambda a, b: a + b, tree(xs[:first]), tree(xs[first:]))


MIXED = [1e16, 1.0, -1e16, 0.1, 3.0, 1e-3, 1e16, -7.5, 0.2]
for n in range(10):
    line("float.sum", MIXED[:n], gives=lambda: tree(MIXED[:n]))
line("float.sum", [0.1] * 10, gives=lambda: tree([0.1] * 10))
line("float.sum", [INF, 1.0, -INF], gives=lambda: tree([INF, 1.0, -INF]))
SORT = [NAN, 2.0, INF, 0.0, -INF, -1.5, NAN, TINY]
line("list.sort", SORT, False, gives=lambda: sorted(SORT, key=rank))
line("list.sort", SORT, True, gives=lambda: sorted(SORT, key=rank, reverse=True))

# ---- shifts, parts, limits ----


def shifted(a, by, width, gives):
    if not 0 <= by < width:
        raise Stop("stop E-CLAIM")
    return gives(by)


for width, signed in WORDS:
    half = 2 ** (width - 1)
    low, high = (-half, half - 1) if signed else (0, 2 * half - 1)
    for a in [low, high, 1, 5, high // 3]:
        for by in [0, 1, width // 2, width - 1, width, -1, MOST]:
            line("int.wrap_shl", a, by, width, signed,
                 gives=lambda: shifted(a, by, width, lambda by: wrap(a * 2**by, width, signed)))
            line("int.wrap_shr", a, by, width, gives=lambda: shifted(a, by, width, lambda by: a // 2**by))


def split(a, parts):
    if parts < 0:
        raise Stop("stop E-CLAIM")
    if parts == 0:
        raise Stop("fail DivByZero")
    if parts > 10**7:
        raise Stop("stop E-RUNTIME")
    each, more = divmod(abs(a), parts)
    sign = -1 if a < 0 else 1
    return [sign * (each + (i < more)) for i in range(parts)]


for a, parts in [(7, 3), (-7, 3), (0, 4), (5, 1), (3, 5), (-3, 5), (1000, 7), (7, 0), (0, 0), (7, -1), (7, -(10**9)),
                 (7, 10**7 + 1), (MOST, 2), (LEAST, 1), (LEAST, 3), (MOST, 10)]:
    line("int.split", a, parts, gives=lambda: split(a, parts))


def clamped(x, lo, hi, key=lambda x: x):
    if key(lo) > key(hi):
        raise Stop("stop E-TYPE-MISMATCH")
    return min(max(x, lo, key=key), hi, key=key)


for x, lo, hi in [(F(1, 3), F(0), F(1)), (F(-1, 3), F(0), F(1)), (F(4, 3), F(0), F(1)), (F(1, 3), F(1, 3), F(1, 3)),
                  (F(1, 2), F(1), F(1, 3)), (F(LEAST), F(LEAST), F(MOST)), (F(1, MOST), F(1, LEAST + 2), F(0))]:
    line("exact.clamp", x, lo, hi, gives=lambda: clamped(x, lo, hi))
for x, lo, hi in [(0.5, 0.0, 1.0), (-0.5, 0.0, 1.0), (1.5, 0.0, 1.0), (NAN, 0.0, 1.0), (NAN, 0.0, NAN), (0.5, 1.0, NAN),
                  (0.5, NAN, 1.0), (0.5, 1.0, 0.0), (INF, -INF, INF), (-INF, 0.0, INF), (0.0, NAN, NAN)]:
    line("float.clamp", x, lo, hi, gives=lambda: clamped(x, lo, hi, rank))


def exactly(x):
    if not math.isfinite(x):
        raise Stop("fail NotFinite")
    return exact(Fraction(x))


for x in [0.0, 0.1, -0.1, 1.08, 1.0, -2.5, 1e30, 1e38, 2.0**126, 2.0**127, -(2.0**127), 2.0**-126, 2.0**-127, 1e-30, TINY,
          HUGE, INF, -INF, NAN]:
    line("float.exact", x, gives=lambda: exactly(x))

# ---- bytes ----

SOME = [b"", b"a", b"ab", b"\x00\xff", bytes(range(8)), b"b"]


def decoded(b):
    try:
        return b.decode("utf-8", "strict")
    except UnicodeDecodeError:
        raise Stop("fail NotText") from None


def at(b, i):
    if not 0 <= i < len(b):
        raise Stop("fail Missing")
    return b[i]


def of_list(xs):
    if any(not 0 <= x <= 255 for x in xs):
        raise Stop("stop E-CLAIM")
    return bytes(xs)


for b in SOME:
    line("bytes.size", b, gives=lambda: len(b))
    line("bytes.list", b, gives=lambda: list(b))
    for n in (-1, 0, 1, 2, 9, MOST):
        line("bytes.index", b, n, gives=lambda: at(b, n))
        line("bytes.take", b, n, gives=lambda: b[: max(n, 0)])
        line("bytes.drop", b, n, gives=lambda: b[max(n, 0):])
    for c in SOME[:4]:
        line("bytes.concat", b, c, gives=lambda: b + c)
        for name, holds in RANK:
            line(f"bytes.{name}", b, c, gives=lambda: holds(b, c))
for b in ["", "aé中😀", "\x00", "\ufeffa", "\U0010ffff", "\ud7ff\ue000"]:
    line("bytes.text", b.encode(), gives=lambda: b)
for b in ["80", "c3", "c0af", "e080af", "f08080af", "eda080", "edbfbf", "f4908080", "f5808080", "e4b8", "61ff", "c328"]:
    line("bytes.text", bytes.fromhex(b), gives=lambda: decoded(bytes.fromhex(b)))
for xs in [[], [0, 255], [256], [-1], [1, 2, 300]]:
    line("bytes.of_list", xs, gives=lambda: of_list(xs))
for n, count in [(0, 1), (258, 2), (258, 1), (-1, 4), (-2, 8), (MOST, 8), (LEAST, 3), (0x0102030405060708, 8),
                 (-2, 17), (5, 17)]:
    for little in (False, True):
        line("bytes.of_int", n, count, little,
             gives=lambda: (n % 2 ** (8 * count)).to_bytes(count, "little" if little else "big"))
for b in ["00", "80", "ff", "0102", "ff80", "010203", "ffffffff", "8000000000000000", "ffffffffffffffff", "0102030405060708"]:
    for little in (False, True):
        for signed in (False, True):
            line("bytes.int", bytes.fromhex(b), little, signed,
                 gives=lambda: int.from_bytes(bytes.fromhex(b), "little" if little else "big", signed=signed))

# ---- a value as text ----


def shown(ty, stored, text):
    line("show", Raw(ty), stored, gives=lambda: text)


for n in [0, 1, -1, 999, 1000, -1500, 10**6, 10**9, 90 * 10**9, -90 * 10**9, 600 * 10**9, 3600 * 10**9, 86400 * 10**9,
          25 * 3600 * 10**9, 61 * 10**9 + 1, MOST, LEAST]:
    shown("Time", n, time_text(n))
for n, scale in [(1990, 2), (-5, 2), (0, 2), (19, 0), (-19, 0), (7, 3), (MOST, 2), (LEAST, 38), (50, 2), (-50, 2),
                 (999, 3)]:
    shown(f"Decimal[{scale}]", n, decimal_text(n, scale))
for n, code, scale in [(1990, "USD", 2), (-5, "EUR", 2), (500, "JPY", 0), (1234, "KWD", 3)]:
    shown(f"Money[{code}]", n, decimal_text(n, scale) + code)
for x in [F(0), F(2), F(1075, 1000), F(-1, 8), F(1, 3), F(-22, 7), F(1, 10**38), F(LEAST), F(MOST, 2)]:
    text, ends = exact_text(x)
    shown("Exact", x, text)
    shown("Exact[USD]", x, text + ("USD" if ends else "[USD]"))
    shown("Exact[USD/EUR]", x, text + "[USD/EUR]")
for ty, n in [("u8", 200), ("i8", -128), ("u64", 2**64 - 1), ("i64", -(2**63)), ("u16", 0), ("i32", 5), ("u32", 7),
              ("i16", -1)]:
    shown(ty, n, f"{n}{ty}")
for n in [1, 7, 2**32 + 5, 0]:
    shown("Id", n, f"Id({n})")
EPOCH = datetime.date(1970, 1, 1)
for y, m, d in [(1970, 1, 1), (2026, 11, 24), (2000, 2, 29), (1900, 3, 1), (1969, 12, 31), (1, 1, 1), (9999, 12, 31),
                (2024, 12, 31), (1600, 2, 29)]:
    assert d <= calendar.monthrange(y, m)[1]
    shown("Date", (datetime.date(y, m, d) - EPOCH).days, f'date"{y:04}-{m:02}-{d:02}"')
    line("print", Raw("Date"), (datetime.date(y, m, d) - EPOCH).days, gives=lambda: f"{y:04}-{m:02}-{d:02}")
for y, m, d in [(1970, 1, 1), (1969, 12, 31), (2026, 12, 27), (2024, 2, 29), (2024, 3, 1), (2100, 2, 28), (2100, 3, 1),
                (1999, 12, 31), (2000, 2, 29), (1, 1, 1), (4, 2, 29), (9999, 12, 31)]:
    day = datetime.date(y, m, d)
    for part, gives in [("year", y), ("month", m), ("day", d), ("weekday", day.isoweekday())]:
        line(f"date.{part}", (day - EPOCH).days, gives=lambda: gives)
for ty, open_, close in [("Url", "url", ""), ("Token", "Token(", ")")]:
    for t in ["https://a.example/b?c=1", 'x"\\{\n']:
        shown(ty, t, open_ + quoted(t) + close)
        line("print", Raw(ty), t, gives=lambda: t)
# Text, scheme, host, port, path, query and fragment, taken apart by hand.
URLS = [
    ("https://a.example/", "https", "a.example", None, "/", None, None),
    ("https://ada:pw@a.example:8443/x/y?q=1#z", "https", "a.example", 8443, "/x/y", "q=1", "z"),
    ("http://[2001:db8::1]:8080/", "http", "[2001:db8::1]", 8080, "/", None, None),
    ("http://[::1]/", "http", "[::1]", None, "/", None, None),
    ("postgres://ada@db.example", "postgres", "db.example", None, "", None, None),
    ("git://a.example:0?q#h", "git", "a.example", 0, "", "q", "h"),
    ("https://a.example//b//?#", "https", "a.example", None, "//b//", "", ""),
    ("https://a.example/#a?b#c/d@e:1", "https", "a.example", None, "/", None, "a?b#c/d@e:1"),
    ("https://a.example/@b:1?c@d:2/?e://f", "https", "a.example", None, "/@b:1", "c@d:2/?e://f", None),
]
for whole, *parts in URLS:
    for name, part in zip(["scheme", "host", "port", "path", "query", "fragment"], parts):
        line(f"url.{name}", whole, gives=lambda: part)
for b in [b"", b"ab\x00", b'"\\\n\t\r{}', bytes([0x7E, 0x7F, 0x80, 0xFF, 0x1F, 0x20])]:
    shown("Bytes", b, bytes_text(b))
TEXTS = [0.0, 1.0, -1.0, 0.1, 0.5, 100.0, 1e20, 1e21, 123456789012345680000.0, 1.5e21, 1e-6, 1.5e-6, 9.99e-7, 1e-7,
         1.5e-7, TINY, SMALLEST, HUGE, -HUGE, INF, -INF, NAN, 1125899906842624.25, 1125899906842624.75, 2.0**53,
         0.30000000000000004, 5e-324, 2.0**-44, 4.35, 1 / 3, 2 / 3, 1e23, 9.5367431640625e-07,
         2.0**60 + 2**9, 4503599627370497.5, 4503599627370496.5, 1.7976931348623157e308]
TEXTS += [of_bits(f"{random.getrandbits(64):016x}") for _ in range(20)]
# Between 2^50 and 2^51 a quarter is the last bit, and one digit after the point is enough: a tie, either way.
TEXTS += [2**50 + random.getrandbits(50) + (0.25, 0.75)[i % 2] for i in range(12)]
TEXTS += [random.getrandbits(50 + i % 4) / 2 ** (i % 4 + 1) for i in range(24)]
for x in TEXTS:
    shown("Float", x, float_text(x))
for x, unit in [(9.81, "m/s^2"), (1.0, "1/s"), (NAN, "m"), (2.5, "m*kg/s^2"), (1.08, "USD/EUR")]:
    shown(f"Float[{unit}]", x, f"{float_text(x)}[{unit}]")
shown("Int[m]", 4, "4[m]")
shown("Int[m/s]", -4, "-4[m/s]")

if __name__ == "__main__":
    (HERE / "values.tsv").write_text("".join(f"{one}\n" for one in dict.fromkeys(LINES)), encoding="utf-8", newline="\n")
