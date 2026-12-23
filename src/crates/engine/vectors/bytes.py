"""What expressions over `Bytes` are, for `engine/tests/numbers.rs`: worked out with Python's `bytes`, from
`docs/idea/28-standard-library.md`, sharing no code with the engine. Run `python3 bytes.py > bytes.tsv`.

The lines are as in `money.py`."""
from itertools import product


def text(b):
    """Bytes as source writes them: printable ASCII as it is, any other byte by its number."""
    known = {0x22: '\\"', 0x5C: "\\\\", 0x0A: "\\n", 0x09: "\\t"}
    return 'b"' + "".join(known.get(x) or (chr(x) if 32 <= x < 127 else f"\\x{x:02x}") for x in b) + '"'


def literal(t):
    """A Text as source writes it."""
    known = {'"': '\\"', "\\": "\\\\", "{": "\\{"}
    return '"' + "".join(known.get(c) or (c if c.isprintable() else f"\\u{{{ord(c):X}}}") for c in t) + '"'


def words(b):
    return "[" + ", ".join(f"{x}u8" for x in b) + "]"


rows = []


def row(expression, wanted, place=""):
    rows.append((expression, place, wanted))


some = [b"", b"a", b"ab", b"b", b"\x00\xff", bytes(range(8)), b'"\\{x}\n\t', "é😀".encode(), b"\xc3", b"\x7f\x80 ~"]
for i, b in enumerate(some):
    print(f"const b{i}: Bytes = {text(b)};")
    row(f"b{i}", text(b))
    row(f"b{i}.size", str(len(b)))
    row(f"b{i}.list", words(b))
    try:
        row(f"b{i}.text() == {literal(b.decode())}", "true")
    except UnicodeDecodeError:
        row(f"b{i}.text()", "NotText")
    for n in (-1, 0, 1, 2, 7, 8, 2**70):
        row(f"b{i}[{n}]", f"{b[n]}u8" if 0 <= n < len(b) else "Missing")
        row(f"b{i}.take({n})", text(b[: max(n, 0)]))
        row(f"b{i}.drop({n})", text(b[max(n, 0):]))
for (i, a), (k, b) in product(enumerate(some), enumerate(some)):
    row(f"b{i} + b{k}", text(a + b))
    for op, holds in [("<", a < b), ("<=", a <= b), (">", a > b), (">=", a >= b), ("==", a == b), ("!=", a != b)]:
        row(f"b{i} {op} b{k}", str(holds).lower())

for bits, signed in product((8, 16, 32, 64), (False, True)):
    w, size = f"{'i' if signed else 'u'}{bits}", bits // 8
    least, most = (-(2 ** (bits - 1)), 2 ** (bits - 1) - 1) if signed else (0, 2**bits - 1)
    middle = int.from_bytes(bytes(range(0x81, 0x89))[:size], "big", signed=signed)
    for n in sorted({least, most, 0, 1, middle, least + 1}):
        name = f"n_{w}_{'m' if n < 0 else ''}{abs(n)}"
        print(f"const {name}: {w} = {n};")
        for order in ("little", "big"):
            b = n.to_bytes(size, order, signed=signed)
            row(f"{name}.to_bytes({order})", text(b))
            row(f"{w}.of_bytes({text(b)}, {order})", f"{n}{w}")
    for wrong in (b"", bytes(size - 1), bytes(size + 1)):
        row(f"{w}.of_bytes({text(wrong)}, little)", "BadLayout")

rows += [
    ('b"ab"', "Bytes", 'b"ab"'),
    ('b"\\x41\\x7E\\xfF"', "", 'b"A~\\xff"'),
    ('b"{not a value}"', "", 'b"{not a value}"'),
    ('b"é"', "", "E-TYPE-MISMATCH"),
    ('b"\\q"', "", "E-UNSUPPORTED"),
    ('b"\\x4"', "", "E-UNSUPPORTED"),
    ('b"\\x+4"', "", "E-UNSUPPORTED"),
    ('b"\\u{41}"', "", "E-UNSUPPORTED"),
    ('b"\\{"', "", "E-UNSUPPORTED"),
    ('"ab"', "Bytes", "E-TYPE-MISMATCH"),
    ('b"ab"', "Text", "E-TYPE-MISMATCH"),
    ('b"ab"', "List[u8]", "E-TYPE-MISMATCH"),
    ('b"ab" == "ab"', "", "E-TYPE-MISMATCH"),
    ('b"ab" < "ab"', "", "E-TYPE-MISMATCH"),
    ('b"ab" + "ab"', "", "E-TYPE-MISMATCH"),
    ('b"ab" + 1', "", "E-TYPE-MISMATCH"),
    ('b"ab" - b"b"', "", "E-TYPE-MISMATCH"),
    ('b"ab" * 2', "", "E-TYPE-MISMATCH"),
    ('b"ab"["a"]', "", "E-TYPE-MISMATCH"),
    ('b"ab"[1u8]', "", "98u8"),
    ('b"ab"[0] + 200', "", "41u8"),
    ('b"ab".text', "", "E-TYPE-MISMATCH"),
    ('b"ab".size()', "", "E-TYPE-MISMATCH"),
    ('b"ab".lower()', "", "E-TYPE-MISMATCH"),
    ('"{b"a"}"', "", "E-PARSE"),
    ('"{b1}!"', "", '"b\\"a\\"!"'),
    ('b"ab".take(n: 1)', "", 'b"a"'),
    ('b"abc" in Set(b"abc")', "", "true"),
    ('Set(b"b", b"", b"a\\x00", b"a")', "", 'Set(b"", b"a", b"a\\x00", b"b")'),
    ('Map(b"k" -> 1)[b"k"]', "", "1"),
    ("5.to_bytes(little)", "", "E-TYPE-MISMATCH"),
    ("5u16.to_bytes()", "", "E-TYPE-ARITY"),
    ("5u16.to_bytes(5)", "", "E-TYPE-MISMATCH"),
    ("5u16.to_bytes(middle)", "", "E-NAME-UNKNOWN"),
    ("5u16.to_bytes(e: big)", "", 'b"\\x00\\x05"'),
    ('u16.of_bytes(b"ab")', "", "E-TYPE-ARITY"),
    ('u16.of_bytes(b"ab", little, big)', "", "E-TYPE-ARITY"),
    ('u16.of_bytes(e: big, b: b"ab")', "", "24930u16"),
    ('u16.of_bytes("ab", big)', "", "E-TYPE-MISMATCH"),
    ('u16.from_bytes(b"ab", big)', "", "E-TYPE-MISMATCH"),
    ("[b0, b1, b3].sum()", "", "E-TYPE-MISMATCH"),
    ("[b3, b1, b2].sort(it)", "", '[b"a", b"ab", b"b"]'),
    ("[b3, b1, b2].sort()", "", '[b"a", b"ab", b"b"]'),
    ("[b3, b1, b2].max()", "", 'b"b"'),
]
for expression, place, wanted in rows:
    print(f"{expression}\t{place}\t{wanted}")
