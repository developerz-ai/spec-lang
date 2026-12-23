"""What expressions over `Decimal`, `Decimal[s]`, `Money` and `%` are, for `engine/tests/numbers.rs`: worked out with
Python's fractions from `docs/idea/28-standard-library.md`, sharing no code with the engine.
Run `python3 money.py > money.tsv`.

A line that starts with `const` belongs to the program every expression stands in. Any other is an expression, the type
its place has when it has one, and the text of its value or the code it is refused with."""
from fractions import Fraction
from itertools import product

LEAST, MOST = -(2**127), 2**127 - 1


def places(x):
    """How many digits after the point `x` has; `None` where they do not end."""
    left, twos, fives = x.denominator, 0, 0
    while left % 2 == 0:
        left, twos = left // 2, twos + 1
    while left % 5 == 0:
        left, fives = left // 5, fives + 1
    return max(twos, fives) if left == 1 else None


def text(x, scale=None, currency=""):
    n = places(x) if scale is None else scale
    if n is None:
        return f"{x.numerator}/{x.denominator}" + (f"[{currency}]" if currency else "")
    units = abs(x) * 10**n
    assert units.denominator == 1, (x, scale)
    digits = str(units.numerator).rjust(n + 1, "0")
    whole, part = digits[: len(digits) - n], digits[len(digits) - n :]
    return ("-" if x < 0 else "") + whole + ("." + part if n else "") + currency


def fits(x):
    return LEAST <= x.numerator <= MOST and x.denominator <= MOST


rows = []


def row(expression, wanted, place=""):
    rows.append((expression, place, wanted))


# What a literal is in its place, and that no digit of it is dropped.
for written in ["0", "5", "0.5", "1.25", "19.99", "1.005", "0.000001", "100", "1e3", "2.5e1", "1_000.10", "0.10"]:
    x = Fraction(written.replace("_", ""))
    row(written, text(x), "Decimal")
    for scale in [0, 1, 2, 6]:
        row(written, text(x, scale) if (places(x) or 0) <= scale else "E-UNIT-ROUND", f"Decimal[{scale}]")
        row(f"-{written}", text(-x, scale) if (places(x) or 0) <= scale else "E-UNIT-ROUND", f"Decimal[{scale}]")
for written, x in [("70%", Fraction(7, 10)), ("0%", Fraction(0)), ("12.5%", Fraction(1, 8)), ("100%", Fraction(1))]:
    row(written, text(x))
    row(written, text(x, 3), "Decimal[3]")
for code, scale in [("USD", 2), ("JPY", 0), ("BHD", 3)]:
    for written in ["0", "7", "19.99", "0.5", "1.234", "0.0001"]:
        x = Fraction(written)
        kept = (places(x) or 0) <= scale
        row(f"{written}{code}", text(x, scale if kept else None, code))
        row(f"{written}{code}", text(x, scale, code) if kept else "E-UNIT-ROUND", f"Money[{code}]")

# Constants with digits of their own, and money: `+ - * / < ==` over all of them.
values = [("1.25", 2, ""), ("-0.05", 2, ""), ("0", 2, ""), ("3.1", 1, ""), ("1000000.000001", 6, ""), ("7", 0, "")]
amounts = [("19.99", 2, "USD"), ("-0.01", 2, "USD"), ("0", 2, "USD"), ("100.00", 2, "USD"), ("5", 0, "JPY"), ("2.500", 3, "BHD")]
named = []
for i, (written, scale, currency) in enumerate(values + amounts):
    kind = f"Money[{currency}]" if currency else f"Decimal[{scale}]"
    print(f"const v{i}: {kind} = {written}{currency};")
    named.append((f"v{i}", Fraction(written), scale, currency))
print("const thirds: Decimal = 1 / 3;".replace("1 / 3", "1.0 / 3"))
named.append(("thirds", Fraction(1, 3), None, ""))
big = Fraction(10**36)
print(f"const big: Money[USD] = {big}USD;")
print(f"const long: Decimal[10] = {10**27}.5;")
for (a, x, s, c), (b, y, t, d) in product(named, named):
    wider = None if s is None or t is None else max(s, t)
    for op, z in [("+", x + y), ("-", x - y)]:
        row(f"{a} {op} {b}", text(z, wider, c) if c == d else "E-UNIT-MISMATCH")
    for op, z in [("<", x < y), ("<=", x <= y), ("==", x == y), ("!=", x != y)]:
        row(f"{a} {op} {b}", str(z).lower() if c == d else "E-UNIT-MISMATCH")
    row(f"{a} * {b}", "E-TYPE-MISMATCH" if c and d else text(x * y, None, c or d))
    if d and c != d:
        row(f"{a} / {b}", "E-TYPE-MISMATCH")
    else:
        row(f"{a} / {b}", "DivByZero" if y == 0 else text(x / y, None, "" if d else c))
for a, x, s, c in named:
    for n in [0, 1, 3, -4]:
        of = f"({n})" if n < 0 else str(n)
        row(f"{a} * {of}", text(x * n, s, c))
        row(f"{of} * {a}", text(x * n, s, c))
        row(f"{a} / {of}", "DivByZero" if n == 0 else text(x / n, None, c))
    for percent in ["20%", "12.5%"]:
        row(f"{a} * {percent}", text(x * Fraction(percent[:-1]) / 100, None, c))
    row(f"-{a}", text(-x, s, c))
    row(f"{a}.abs()", text(abs(x), s, c))
    row(f"{a}.min({a})", text(x, s, c))
    row(f'"{{{a}}}"', f'"{text(x, s, c)}"')
    if not c:
        for n in range(4):
            row(f"{a} ^ {n}", text(x**n))
        row(f"{a} ^ (-1)", "E-CLAIM")
        row(f"{a} + 0.5", text(x + Fraction(1, 2), None if s is None else s) if s != 0 else "E-UNIT-ROUND")
        row(f"0.5 < {a}", str(Fraction(1, 2) < x).lower() if s != 0 else "E-UNIT-ROUND")

# Parts that sum to the whole: the first ones take what is left over.
for amount, currency, scale in [("100.00", "USD", 2), ("-1.00", "USD", 2), ("0.02", "USD", 2), ("0", "USD", 2), ("10", "JPY", 0)]:
    units = Fraction(amount) * 10**scale
    size, sign = abs(units.numerator), -1 if units < 0 else 1
    for n in [1, 2, 3, 7]:
        each, left = divmod(size, n)
        parts = [Fraction(sign * (each + (i < left)), 10**scale) for i in range(n)]
        assert sum(parts) == Fraction(amount)
        row(f"({amount}{currency}).split({n})", "[" + ", ".join(text(part, scale, currency) for part in parts) + "]")
row("1USD.split(0)", "DivByZero")
row("big.split(10_000_001)", "E-RUNTIME")

# A number with digits is kept in units of its last one, and those have 128 bits to stand in.
for expression, x in [("big", big), ("-big", -big), ("big + big", 2 * big), ("big - -big", 2 * big), ("big * 2", 2 * big)]:
    row(expression, text(x, 2, "USD") if LEAST <= x * 100 <= MOST else "E-RUNTIME")
row("big * 2.0", text(2 * big, None, "USD"))
row("(big * 2.0).round(half_even)", "E-RUNTIME", "Money[USD]")
row("(big * 1.5).round(half_even)", text(big * 3 / 2, 2, "USD"), "Money[USD]")
row("[big, big, -big].sum()", "E-RUNTIME")
row("long * 10", text(Fraction(10**28 + 5), 10))
row("long * 100", "E-RUNTIME")
row("2e36USD", "E-UNSUPPORTED", "Money[USD]")
row("2e36USD * 1.0", "E-UNSUPPORTED")
row("1e60USD", "E-UNSUPPORTED", "Money[USD]")
row("1USD * 1e60", "E-UNSUPPORTED")
row("1e60", "E-UNSUPPORTED", "Decimal[2]")
row("1USD * 0.005 == 0.005USD", "true")
row("0.005USD + 1USD", "1.005USD")
row("0.005USD", "E-UNIT-ROUND", "Money[USD]")
row("-0.005USD", "E-UNIT-ROUND", "Money[USD]")
for written, whole in [("1e9", "1000000000"), ("2.5e1", "25"), ("0.5", "E-TYPE-MISMATCH"), ("50%", "E-TYPE-MISMATCH")]:
    row(written, whole, "Int")
row("1USD.split(-1)", "E-CLAIM")

rows += [
    ("12.decimal", "", "12"),
    ("12.decimal / 5", "", "2.4"),
    ("[v0, v1].sum()", "", "1.20"),
    ("[v6, v7, v9].sum()", "", "119.98USD"),
    ("[v6].filter(it < v8).sum()", "", "0.00USD"),
    ("[1, 2].sum(n => n * 0.25)", "", "0.75"),
    ("[v9, v7, v6].sort()", "", "[-0.01USD, 19.99USD, 100.00USD]"),
    ("[v9, v7, v6].max()", "", "100.00USD"),
    ("Set(v0, 1.25, v2).size", "", "2"),
    ("v6 in 0USD..=20USD", "", "true"),
    ("v9 in 0USD..<100USD", "", "false"),
    ("v6 * 120% in 0USD..=v9", "", "true"),
    ("v6 * 7%", "Money[USD]", "E-UNIT-ROUND"),
    ("v0 / 3", "Decimal[2]", "E-UNIT-ROUND"),
    ("v0 * 2", "Decimal[2]", "2.50"),
    ("v4", "Decimal[2]", "E-UNIT-ROUND"),
    ("v3", "Decimal[2]", "E-TYPE-MISMATCH"),
    ("v0 + 1USD", "", "E-UNIT-MISMATCH"),
    ("1 + v6", "", "E-TYPE-MISMATCH"),
    ("v6 + 1", "", "E-TYPE-MISMATCH"),
    ("v0 mod 2", "", "E-TYPE-MISMATCH"),
    ("v6 ^ 2", "", "E-TYPE-MISMATCH"),
    ("(1.5 + 2) * 2", "", "7"),
    ("1.5 * 2 + 1", "Decimal", "4"),
    ("0.15 * 0.15", "Decimal[2]", "E-UNIT-ROUND"),
    ("0.1 + 0.2 == 0.3", "", "true"),
    ("Some(0.5)", "Option[Decimal[2]]", "Some(0.50)"),
    ("[1, 0.5]", "List[Decimal[1]]", "[1.0, 0.5]"),
    ("0.00000000000000000000000000000000000001", "", "0.00000000000000000000000000000000000001"),
    ("0.00000000000000000001 / 7 / 100000000000000000000 / 100000000000000000000", "", "E-RUNTIME"),
]
for expression, place, wanted in rows:
    print(f"{expression}\t{place}\t{wanted}")
