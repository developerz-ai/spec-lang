"""What expressions over `Time` are, for `engine/tests/numbers.rs`: worked out with Python's integers and fractions from
`docs/idea/28-standard-library.md`, sharing no code with the engine. Run `python3 time.py > time.tsv`.

A line is an expression, the type of its place, which none needs, and the text of its value, or the code and the first words of the error."""
from decimal import Decimal
from fractions import Fraction
from itertools import product
from math import ceil, floor, trunc

UNITS = [("d", 86400 * 10**9), ("h", 3600 * 10**9), ("min", 60 * 10**9), ("s", 10**9), ("ms", 10**6), ("us", 10**3), ("ns", 1)]


def text(nanos):
    if nanos == 0:
        return "0s"
    symbol, size = next((symbol, size) for symbol, size in UNITS if nanos % size == 0)
    return f"{nanos // size if nanos > 0 else -(-nanos // size)}{symbol}"


def value(literal):
    """The nanoseconds of a literal as written, exactly."""
    digits = literal.rstrip("abcdefghijklmnopqrstuvwxyz")
    size = dict(UNITS)[literal[len(digits):]]
    return Fraction(digits.replace("_", "")) * size


def literal(nanos):
    """A Time as an expression: a sign is an operator."""
    return text(nanos) if nanos >= 0 else f"(-{text(-nanos)})"


def show(x):
    """A Float written out, as the language does between 10^-6 and 10^21. Python's shortest digits are the language's."""
    written = f"{Decimal(repr(x)):f}"
    return written if "." in written else written + ".0"


rows = []
for written in ["0s", "0d", "1ns", "999ns", "1_000ns", "1us", "1500us", "0.5us", "90s", "60s", "1.5h", "0.25d", "1h", "24h", "25h",
                "36h", "7d", "0.000001s", "1.000000001s", "100ms", "1_000_000_000ns", "2.5min", "16.7ms"]:
    nanos = value(written)
    assert nanos.denominator == 1
    rows.append((written, text(nanos.numerator)))
for written in ["0.5ns", "1.0000000001s", "0.0001us", "0.33333333333min"]:
    assert value(written).denominator != 1
    rows.append((written, "E-UNIT-ROUND"))

times = [0, 1, -1, 10**9, 90 * 10**9, -(5 * 60 * 10**9), 3600 * 10**9, 333_333_333, 7 * 86400 * 10**9, -(1500 * 10**6)]
for a, b in product(times, times):
    rows.append((f"{literal(a)} + {literal(b)}", text(a + b)))
    rows.append((f"{literal(a)} - {literal(b)}", text(a - b)))
    rows.append((f"{literal(a)} < {literal(b)}", "true" if a < b else "false"))
    rows.append((f"{literal(a)} == {literal(b)}", "true" if a == b else "false"))
    if b != 0 and (a == 0 or 1e-6 <= abs(a / b) < 1e21):
        rows.append((f"{literal(a)} / {literal(b)}", show(a / b if a else 0.0)))
for n, a in product([0, 1, -1, 3, 60, -7], times):
    of = f"({n})" if n < 0 else f"{n}"
    rows.append((f"{of} * {literal(a)}", text(n * a)))
    rows.append((f"{literal(a)} * {of}", text(n * a)))
for a in times:
    rows.append((f"-{literal(a)}", text(-a)))
    rows.append((f"{literal(a)}.abs()", text(abs(a))))
    rows.append((f"{literal(a)}.min(1s)", text(min(a, 10**9))))
    rows.append((f"{literal(a)}.max(1s)", text(max(a, 10**9))))
    rows.append((f"{literal(a)}.clamp(0s, hi: 1min)", text(min(max(a, 0), 60 * 10**9))))
    rows.append((f"{literal(a)} in 0s..=1h", "true" if 0 <= a <= 3600 * 10**9 else "false"))
    rows.append((f"{literal(a)} in 0s..<1h", "true" if 0 <= a < 3600 * 10**9 else "false"))
rows += [
    ("1s / 0s", "inf"),
    ("(-1s) / 0s", "-inf"),
    ("0s / 0s", "nan"),
    ('"{90s} {0s} {1.5h}"', '"90s 0s 90min"'),
    ("[2min, 1s, 90s].sort()", "[1s, 90s, 2min]"),
    ("Map(1h -> 1, 1s -> 2)", "Map(1s -> 2, 1h -> 1)"),
    ("[1s, 2s].max()", "2s"),
    ("5s / 2", "E-OPEN"),
    ("5s + 2", "E-TYPE-MISMATCH"),
    ("2 - 5s", "E-TYPE-MISMATCH"),
    ("2s * 2s", "E-TYPE-MISMATCH"),
    ("5s < 2", "E-TYPE-MISMATCH"),
    ("170141183460469231731687303715884105727ns + 1ns", "E-RUNTIME"),
    ("[1s, 90ms, -1h].sum()", "-3598910ms"),
    ("Set(1s, 1s, 2s).sum()", "3s"),
    ("[1, 2].sum(n => n * 1h)", "3h"),
    ("[1h, 2h].sum(t => if t > 1h then 2 else 1)", "3"),
    ("[1s].filter(it > 1s).sum()", "0s"),
    ("[1s].filter(it > 1s).sum(t => if t > 1h then 2 else 1)", "0"),
]
# The same six ways for a Time and for an Int.
MODES = {
    "floor": floor,
    "ceil": ceil,
    "trunc": trunc,
    "away": lambda q: floor(q) if q < 0 else ceil(q),
    "half_even": round,
    "half_away": lambda q: floor(q + Fraction(1, 2)) if q >= 0 else ceil(q - Fraction(1, 2)),
}
for mode, rounded in MODES.items():
    for a, b in product([0, 5, -5, 6, 7, -7, 15, -15], [2, -2, 3, -10]):
        whole = [f"({n})" if n < 0 else f"{n}" for n in (a, b)]
        rows.append((f"{whole[0]}.div({whole[1]}, {mode})", str(rounded(Fraction(a, b)))))
        spans = [literal(n * 30 * 10**9) for n in (a, b)]
        rows.append((f"{spans[0]}.div({spans[1]}, {mode})", str(rounded(Fraction(a, b)))))
rows += [
    ("7.div(0, floor)", "DivByZero"),
    ("1s.div(0s, half_even)", "DivByZero"),
    ("100ms.div(mode: ceil, b: 16.7ms)", "6"),
    ("7.div(2, sideways)", "E-NAME-UNKNOWN"),
]
for expression, wanted in rows:
    print(f"{expression}\t\t{wanted}")
