"""What expressions over `Float` are, for `engine/tests/numbers.rs`: worked out with Python's floats, which are binary64
too, and with fractions where the answer is exact, from `docs/idea/28-standard-library.md` and
`docs/idea/05-effects-and-trust.md`, sharing no code with the engine. Run `python3 floats.py > floats.tsv`.

The lines are as in `money.py`."""
import math
from fractions import Fraction
from itertools import product

from shown import text


def divided(x, y):
    if y == 0 or math.isnan(y):
        return math.nan if x == 0 or math.isnan(x) or math.isnan(y) else math.copysign(math.inf, x)
    return x / y


def rank(x):
    """The one NaN is the greatest number."""
    return (1, 0.0) if math.isnan(x) else (0, x)


def tree(xs):
    if len(xs) < 2:
        return xs[0] if xs else 0.0
    m = 1
    while 2 * m < len(xs):
        m *= 2
    return tree(xs[:m]) + tree(xs[m:])


ROUND = {
    "floor": math.floor,
    "ceil": math.ceil,
    "trunc": math.trunc,
    "away": lambda q: math.floor(q) if q < 0 else math.ceil(q),
    "half_even": round,
    "half_away": lambda q: math.floor(q + Fraction(1, 2)) if q >= 0 else math.ceil(q - Fraction(1, 2)),
}

rows = []


def row(expression, wanted, place=""):
    rows.append((expression, place, wanted))


written = ["0.0", "1.0", "-1.5", "0.1", "0.2", "2.5", "-0.5", "1e300", "5e-324", "123456.789", "1e21", "0.000001", "0.0000001",
           "9007199254740993.0", "1.7976931348623157e308"]
values = [(w, float(w)) for w in written] + [("1.0 / 0.0", math.inf), ("-1.0 / 0.0", -math.inf), ("0.0 / 0.0", math.nan)]
for i, (w, x) in enumerate(values):
    print(f"const f{i}: Float = {w};")
floats = [(f"f{i}", x) for i, (_, x) in enumerate(values)]
for (a, x), (b, y) in product(floats, floats):
    for op, z in [("+", x + y), ("-", x - y), ("*", x * y), ("/", divided(x, y))]:
        row(f"{a} {op} {b}", text(z))
    for op, z in [("<", rank(x) < rank(y)), ("<=", rank(x) <= rank(y)), ("==", rank(x) == rank(y))]:
        row(f"{a} {op} {b}", str(z).lower())
    row(f"{a}.min({b})", text(min(x, y, key=rank)))
    row(f"{a}.max({b})", text(max(x, y, key=rank)))
# Products one after another: each rounds, so squares would give another number.
powers = [1.1, 0.7, -3.3, 1.0000001]
for i, x in enumerate(powers):
    print(f"const p{i}: Float = {x};")
for (i, x), n in product(enumerate(powers), [5, 7, 13, 100, 1000]):
    power = 1.0
    for _ in range(n):
        power *= x
    row(f"p{i} ^ {n}", text(power))
for a, x in floats:
    row(a, text(x))
    row(f"-{a}", text(-x))
    row(f"{a}.abs()", text(abs(x)))
    row(f"{a}.sqrt()", text(math.nan if x < 0 else math.sqrt(x)))
    row(f"{a} * 3", text(x * 3.0))
    row(f"3 * {a}", text(3.0 * x))
    row(f"1 - {a}", text(1.0 - x))
    row(f"{a} / 4", text(x / 4.0))
    row(f"{a} < 1", str(rank(x) < rank(1.0)).lower())
    row(f"{a} in 0..=1", str(rank(0.0) <= rank(x) <= rank(1.0)).lower())
    row(f"{a} in -0.5..<2.5", str(rank(-0.5) <= rank(x) < rank(2.5)).lower())
    row(f"{a} * 250ms", text(x * 0.25, "[s]"))
    row(f"{a} / 1min", text(x / 60.0, "[1/s]"))
    for n in range(4):
        power = 1.0
        for _ in range(n):
            power *= x
        row(f"{a} ^ {n}", text(power))
    row(f"{a} ^ (-1)", "E-CLAIM")
    for mode, rounded in ROUND.items():
        if math.isfinite(x):
            whole = rounded(Fraction(x))
            row(f"{a}.round({mode})", str(whole) if -(2**127) <= whole < 2**127 else "E-RUNTIME")
        else:
            row(f"{a}.round({mode})", "NotFinite")

third = 1 / 3
rows += [
    ("[f3, f4, f3, f4, f3, f4, f3].sum()", "", text(tree([0.1, 0.2, 0.1, 0.2, 0.1, 0.2, 0.1]))),
    ("[f7, f3, -f7].sum()", "", text(tree([1e300, 0.1, -1e300]))),
    ("[f3].filter(it > 1).sum()", "", "0.0"),
    ("(1..=10).sum(n => n.float / 10)", "", text(tree([n / 10 for n in range(1, 11)]))),
    ("[f17, f5, f16, f0].sort()", "", "[-inf, 0.0, 2.5, nan]"),
    ("[f17, f5].max()", "", "nan"),
    ("7.float", "", "7.0"),
    ("9007199254740993.float", "", "9007199254740992.0"),
    ("1.float / 3", "", text(third)),
    ("0.1 + 0.2", "Float", text(0.1 + 0.2)),
    ("0.1 + 0.2 == 0.3", "", "true"),
    ("f3 + f4 == 0.3", "", "false"),
    ("0.1 * 3", "Float", text(0.1 * 3.0)),
    ("1 / 3", "Float", "E-OPEN"),
    ("1.0 / 3", "Float", text(third)),
    ("70%", "Float", "0.7"),
    ("5", "Float", "5.0"),
    ("[1, 0.5]", "List[Float]", "[1.0, 0.5]"),
    ("Some(2)", "Option[Float]", "Some(2.0)"),
    ('"{f3} {f10}"', "", '"0.1 1e21"'),
    ("f3 + 1USD", "", "E-TYPE-MISMATCH"),
    ("f3 * 2.decimal", "", "E-TYPE-MISMATCH"),
    ("f3 * 1USD", "", "E-TYPE-MISMATCH"),
    ("1USD * f3", "", "E-TYPE-MISMATCH"),
    ("1USD / f3", "", "E-TYPE-MISMATCH"),
    ("f3 + 2.decimal", "", "E-TYPE-MISMATCH"),
    ("f3 + 1s", "", "E-TYPE-MISMATCH"),
    ("f3 mod 2", "", "E-TYPE-MISMATCH"),
    ("f3 * 1s + f3", "", "E-UNIT-MISMATCH"),
    ("7.sqrt()", "", "E-TYPE-MISMATCH"),
    ("2.5e0", "Float", "2.5"),
    ("1e400", "Float", "E-UNSUPPORTED"),
]
for expression, place, wanted in rows:
    print(f"{expression}\t{place}\t{wanted}")
