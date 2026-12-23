"""What expressions over machine words are, for `engine/tests/numbers.rs`: worked out with Python's whole numbers of any
size, from `docs/idea/28-standard-library.md`, sharing no code with the engine. Run `python3 words.py > words.tsv`.

The lines are as in `money.py`."""
from fractions import Fraction
from itertools import product
from math import ceil, floor, trunc

ROUND = {
    "floor": floor,
    "ceil": ceil,
    "trunc": trunc,
    "away": lambda q: floor(q) if q < 0 else ceil(q),
    "half_even": round,
    "half_away": lambda q: floor(q + Fraction(1, 2)) if q >= 0 else ceil(q - Fraction(1, 2)),
}
rows = []


def row(expression, wanted, place=""):
    rows.append((expression, place, wanted))


def written(n):
    return f"({n})" if n < 0 else str(n)


for bits, signed in product([8, 16, 32, 64], [False, True]):
    w = ("i" if signed else "u") + str(bits)
    least, most = (-(1 << (bits - 1)), (1 << (bits - 1)) - 1) if signed else (0, (1 << bits) - 1)

    def wrap(n):
        n %= 1 << bits
        return n - (1 << bits) if n > most else n

    def text(n):
        return f"{n}{w}"

    def fitting(n):
        return text(n) if least <= n <= most else "E-CLAIM"

    values = sorted({least, least + 1, 0, 1, 2, 7, most // 3, most - 1, most} | ({-1, -7} if signed else set()))
    for i, n in enumerate(values):
        print(f"const {w}_{i}: {w} = {n};")
    names = [(f"{w}_{i}", n) for i, n in enumerate(values)]
    for (a, x), (b, y) in product(names, names):
        for op, n in [("+", x + y), ("-", x - y), ("*", x * y)]:
            row(f"{a} {op} {b}", text(wrap(n)))
        for op, n in [("band", x & y), ("bor", x | y), ("bxor", x ^ y)]:
            row(f"{a} {op} {b}", text(wrap(n)))
        row(f"{a} mod {b}", text(x % y) if y else "DivByZero")
        row(f"{a} < {b}", str(x < y).lower())
        row(f"{a}.max({b})", text(max(x, y)))
        for mode in ROUND if abs(y) in (0, 1, 2, 7) else ["floor"]:
            row(f"{a}.div({b}, {mode})", fitting(ROUND[mode](Fraction(x, y))) if y else "DivByZero")
    for a, x in names:
        low = x % (1 << bits)
        binary = f"{low:0{bits}b}"
        row(a, text(x))
        row(f"{a}.int", str(x))
        row(f'"{{{a}}}"', f'"{text(x)}"')
        row(f"-{a}", text(wrap(-x)))
        row(f"{a}.abs()", fitting(abs(x)))
        row(f"{a}.invert()", text(wrap(~x)))
        row(f"{a}.count_ones()", str(binary.count("1")))
        row(f"{a}.leading_zeros()", str(bits - len(binary.lstrip("0"))))
        row(f"{a}.trailing_zeros()", str(bits - len(binary.rstrip("0")) if low else bits))
        for n in [0, 1, bits - 1]:
            row(f"{a} shl {n}", text(wrap(x << n)))
            row(f"{a} shr {n}", text(x >> n))
        for n in [bits, -1]:
            row(f"{a} shl ({n})", "E-CLAIM")
            row(f"{a} shr ({n})", "E-CLAIM")
        row(f"{a} shl 3u16", text(wrap(x << 3)))
        for n in [0, 1, 2, 5, 64, 10**30 + 1]:
            row(f"{a} ^ {n}", text(wrap(pow(x, n, 1 << bits))))
        row(f"{a} ^ (-1)", "E-CLAIM")
        row(f"{a} + 1", text(wrap(x + 1)))
        row(f"1 + {a}", text(wrap(1 + x)))
        row(f"3 * {a}", text(wrap(3 * x)))
        row(f"3 band {a}", text(wrap(3 & x)))
        row(f"{a} in 0..=2", str(0 <= x <= 2).lower())
        row(f"{a} / 2", "E-OPEN")
    for n in [least - 1, least, 0, 1, most, most + 1, 300, -300, 1 << 100, -(1 << 100) + 5]:
        row(f"{w}({n})", fitting(n))
        row(f"{w}.wrap({n})", text(wrap(n)))
        row(written(n), fitting(n), w)
    row(f"1{w}", f"1{w}")
    row(f"1.5{w}", "E-CLAIM")
    other = "u16" if w != "u16" else "u8"
    row(f"{w}_0 + 1{other}", "E-TYPE-MISMATCH")
    row(f"{w}_0 == 1{other}", "E-TYPE-MISMATCH")
    row(f"1{other}", "E-TYPE-MISMATCH", w)
rows += [
    ("[10, 20, 30][1u8]", "", "20"),
    ("[10, 20, 30][3u8]", "", "Missing"),
    ("1 shl 4u8", "", "16"),
    ("1 shl 126u8", "", str(2**126)),
    ("1 shl 127u8", "", "E-RUNTIME"),
    ("3 shl 126u8", "", "E-RUNTIME"),
    ("1 shl 200u8", "", "E-RUNTIME"),
    ("(-1) shl 1u8", "", "E-TYPE-MISMATCH"),
    ("1 shl (-1i8)", "", "E-TYPE-MISMATCH"),
    ("5 shr 1u8", "", "2"),
    ("5 shr 200u8", "", "0"),
    ("[3u8, 1, 2].sort()", "", "[1u8, 2u8, 3u8]"),
    ("[1, 2]", "List[u8]", "[1u8, 2u8]"),
    ("Some(7)", "Option[i64]", "Some(7i64)"),
    ("Map(1 -> 2)", "Map[u8, i8]", "Map(1u8 -> 2i8)"),
    ("0.5 * 2u8", "", "E-TYPE-MISMATCH"),
]
for expression, place, wanted in rows:
    print(f"{expression}\t{place}\t{wanted}")
