"""What quantities are, for `engine/tests/numbers.rs`: worked out with Python's floats and fractions and a table of units of
its own, from `docs/idea/30-type-rules.md` (units), `docs/idea/28-standard-library.md` and the SI brochure, sharing no
code with the engine. Run `python3 units.py > units.tsv`.

The lines are as in `money.py`."""
import math
from decimal import Decimal
from fractions import Fraction as F
from itertools import product

from shown import text

BASE = ["m", "kg", "s", "A", "K", "mol", "cd", "rad"]
CURRENCIES = ["USD", "EUR"]
SI = {
    "m": (1, {"m": 1}),
    "g": (F(1, 1000), {"kg": 1}),
    "s": (1, {"s": 1}),
    "min": (60, {"s": 1}),
    "h": (3600, {"s": 1}),
    "ms": (F(1, 1000), {"s": 1}),
    "K": (1, {"K": 1}),
    "rad": (1, {"rad": 1}),
    "Hz": (1, {"s": -1}),
    "N": (1, {"kg": 1, "m": 1, "s": -2}),
    "J": (1, {"kg": 1, "m": 2, "s": -2}),
    "W": (1, {"kg": 1, "m": 2, "s": -3}),
    "V": (1, {"kg": 1, "m": 2, "s": -3, "A": -1}),
    "A": (1, {"A": 1}),
    "Pa": (1, {"kg": 1, "m": -1, "s": -2}),
    "USD": (1, {"USD": 1}),
    "EUR": (1, {"EUR": 1}),
}
PREFIX = {"k": 1000, "c": F(1, 100), "m": F(1, 1000), "u": F(1, 10**6), "M": 10**6, "G": 10**9}


def times(u, v, n=1):
    out = dict(u)
    for atom, power in v.items():
        out[atom] = out.get(atom, 0) + n * power
    return {atom: power for atom, power in out.items() if power}


def unit(symbol):
    if symbol in SI:
        factor, powers = SI[symbol]
        return F(factor), powers
    factor, powers = SI[symbol[1:]]
    return F(PREFIX[symbol[0]]) * factor, powers


def product_of(over, under):
    """The factor and the powers of a list of symbols over another."""
    factor, powers = F(1), {}
    for symbols, sign in [(over, 1), (under, -1)]:
        for symbol in symbols:
            f, p = unit(symbol)
            factor *= f**sign
            powers = times(powers, p, sign)
    return factor, powers


def written(powers):
    if not powers:
        return ""
    atoms = [a for a in BASE + CURRENCIES if a in powers]
    one = lambda a, n: a if n == 1 else f"{a}^{n}"
    over = "*".join(one(a, powers[a]) for a in atoms if powers[a] > 0) or "1"
    return f"[{over}{''.join('/' + one(a, -powers[a]) for a in atoms if powers[a] < 0)}]"


def exact(x):
    """The fraction a float is."""
    return F(*x.as_integer_ratio())


rows = []


def row(expression, wanted, place=""):
    rows.append((expression, place, wanted))


def quantity(x, powers):
    return text(x, written(powers))


# Literals: one rounding of the exact value.
for number, symbol in product(["1", "2.5", "0.1", "36", "1e3"], ["m", "km", "cm", "mm", "kg", "g", "mg", "Hz", "kHz", "MHz", "N", "J", "kJ", "W", "kW", "mV", "A", "K", "rad", "kPa"]):
    factor, powers = unit(symbol)
    row(f"{number}{symbol}", quantity(float(F(number) * factor), powers))
for number, source, over, under in [
    ("36", "km/h", ["km"], ["h"]),
    ("9.81", "m/s^2", ["m"], ["s", "s"]),
    ("9.81", "m/s²", ["m"], ["s", "s"]),
    ("1", "kg*m/s^2", ["kg", "m"], ["s", "s"]),
    ("100", "m/min", ["m"], ["min"]),
    ("0.06", "1/rad", [], ["rad"]),
    ("3", "J/g", ["J"], ["g"]),
    ("5", "s", ["s"], []),
    ("7", "ms", ["ms"], []),
    ("1.08", "USD/EUR", ["USD"], ["EUR"]),
    ("2", "N/N", ["N"], ["N"]),
    ("4", "1/(m*s)", [], ["m", "s"]),
]:
    factor, powers = product_of(over, under)
    row(f"{number}[{source}]", quantity(float(F(number) * factor), powers))
for celsius in ["80", "0", "-5", "36.6"]:
    if celsius[0] != "-":
        row(f"{celsius}°C", quantity(float(F(celsius) + F("273.15")), {"K": 1}))
for number, size in [("4KiB", 4096), ("1B", 1), ("3MiB", 3 << 20), ("2GiB", 2 << 30)]:
    row(number, str(size), "Int")
    row(number, str(size))
for number in ["0.3KiB", "1.5KiB", "1.0B"]:
    row(number, "E-UNIT-ROUND")

# What two of them give.
values = [("3.0", "m", 3.0), ("0.1", "m", 0.1), ("2.5", "kg", 2.5), ("9.81", "m/s^2", 9.81), ("-4.0", "m/s", -4.0), ("0.7", "", 0.7)]
powers = {"m": {"m": 1}, "kg": {"kg": 1}, "m/s^2": {"m": 1, "s": -2}, "m/s": {"m": 1, "s": -1}, "": {}}
names = []
for i, (number, u, x) in enumerate(values):
    kind = f"Float[{u}]" if u else "Float"
    size = number.lstrip("-")
    literal = f"{size}[{u}]" if u else size
    print(f"const q{i}: {kind} = {'-' if x < 0 else ''}{literal};")
    names.append((f"q{i}", x, powers[u]))
for (a, x, u), (b, y, v) in product(names, names):
    same = u == v
    row(f"{a} + {b}", quantity(x + y, u) if same else "E-UNIT-MISMATCH")
    row(f"{a} - {b}", quantity(x - y, u) if same else "E-UNIT-MISMATCH")
    row(f"{a} * {b}", quantity(x * y, times(u, v)))
    row(f"{a} / {b}", quantity(x / y, times(u, v, -1)))
    row(f"{a} < {b}", str(x < y).lower() if same else "E-UNIT-MISMATCH")
    if same:
        row(f"{a}.min({b})", quantity(min(x, y), u))
for a, x, u in names:
    row(f"-{a}", quantity(-x, u))
    row(f"{a}.abs()", quantity(abs(x), u))
    row(f"{a} ^ 2", quantity(x * x, times(u, u)))
    row(f"{a}²", quantity(x * x, times(u, u)))
    row(f"({a} * {a}).sqrt()", quantity(math.sqrt(x * x), u))
    row(f"{a}.sqrt()", "E-UNIT-MISMATCH" if u else quantity(math.sqrt(x), {}))
    row(f"{a} * 2", quantity(x * 2.0, u))
    row(f"2 * {a}", quantity(2.0 * x, u))
    row(f"{a} / 4", quantity(x / 4.0, u))
    row(f"1 / {a}", quantity(1.0 / x, times({}, u, -1)))
    row(f"{a} * 500ms", quantity(x * 0.5, times(u, {"s": 1})))
    row(f"{a} / 2min", quantity(x / 120.0, times(u, {"s": -1})))
    row(f"{a} > 0", "E-TYPE-MISMATCH" if u else str(x > 0).lower())
    row(f"[{a}, {a}, {a}].sum()", quantity((x + x) + x, u))
    row(f"{a}.round(floor)", "E-UNIT-MISMATCH" if u else str(math.floor(x)))
row("(q0 / 1cm).round(half_even)", str(round(F(3.0 / 0.01))))
row("(q0 / 10ms).abs()", quantity(3.0 / 0.01, {"m": 1, "s": -1}))

# A rate turns money into other money, exactly: a float is a fraction.
for amount, rate in product(["100.00", "0.01", "-19.99"], ["1.08", "0.9259", "3.0"]):
    value = F(amount) * exact(float(rate))
    sign, amount = ("-", amount[1:]) if amount[0] == "-" else ("", amount)
    row(f"({sign}{amount}EUR * {rate}[USD/EUR]).round(half_even)", f"{'-' if value < 0 else ''}{abs(round(value * 100)) // 100}.{abs(round(value * 100)) % 100:02}USD", "Money[USD]")
row("(1EUR * (1.0[USD/EUR] / (q5 - q5))).round(half_even)", "NotFinite", "Money[USD]")
row("1EUR * 1.08[USD/EUR]", f"{Decimal(1.08)}USD")
row("1EUR * 2[EUR/USD]", "E-TYPE-MISMATCH")

# `±`: absolute, or a share where the right side is a percent and the left is none.
for x, by, lo, hi in [
    ("5m", "0.1m", quantity(5.0 - 0.1, {"m": 1}), quantity(5.0 + 0.1, {"m": 1})),
    ("5m", "2%", quantity(5.0 - 5.0 * 0.02, {"m": 1}), quantity(5.0 + 5.0 * 0.02, {"m": 1})),
    ("q4", "10%", quantity(-4.0 - 4.0 * 0.1, {"m": 1, "s": -1}), quantity(-4.0 + 4.0 * 0.1, {"m": 1, "s": -1})),
    ("7", "2", "5", "9"),
    ("90s", "30s", "1min", "2min"),
    ("100USD", "1.50USD", "98.50USD", "101.50USD"),
    ("100USD", "2%", "98USD", "102USD"),
    ("70%", "2%", "0.68", "0.72"),
    ("0.5", "10%", "0.45", "0.55"),
]:
    row(f"{x} ± {by}", f"{lo}..={hi}")
rows += [
    ("5.05m in 5m ± 0.1m", "", "true"),
    ("5.2m in 5m ± 0.1m", "", "false"),
    ("q4 in q4 ± 1%", "", "true"),
    ("99USD in 100USD ± 1%", "", "true"),
    ("98.99USD in 100USD ± 1%", "", "false"),
    ("7 in 5 ± 1", "", "false"),
    ("6 in 5 ± 1", "", "true"),
    ("7 ± 10%", "", "E-TYPE-MISMATCH"),
    ("90s ± 10%", "", "E-TYPE-MISMATCH"),
    ("5m in 5m ± 1s", "", "E-TYPE-MISMATCH"),
    ("q0 in 1m..=2m", "", "false"),
    ("3kgs", "", "E-NAME-UNKNOWN"),
    ("3[furlong]", "", "E-NAME-UNKNOWN"),
    ("3m[m]", "", "E-UNIT-MISMATCH"),
    ("3[m+s]", "", "E-UNIT-MISMATCH"),
    ("3kg", "Float[km]", "E-UNIT-MISMATCH"),
    ("3kg", "Float[kg]", "3.0[kg]"),
    ("3kg", "Int", "E-TYPE-MISMATCH"),
    ("3kg", "Float", "E-UNIT-MISMATCH"),
]
for expression, place, wanted in rows:
    print(f"{expression}\t{place}\t{wanted}")
