#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") and
nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 vectors.py digests > digests.tsv     the digest of every check at the default settings
    python3 vectors.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from datetime import date, timedelta

M64 = (1 << 64) - 1
RUNS, TRACES, STEPS, PREFIX = 100, 200, 40, 10
TRIES, WORLD_TRIES, SETS, NESTED = 400, 200, 8, 5
MOST = [40, 8, 3, 2]
LEAST_INT, MOST_INT = -(1 << 127), (1 << 127) - 1
EPOCH = date(1970, 1, 1)


URL = [
    (1, ["https://", "https://", "https://", "http://", "wss://", "postgres://"]),
    (8, ["ada@", "ada:pw@"]),
    (1, ["a.example", "b.example", "www.a.example", "localhost", "127.0.0.1", "10.0.0.1", "[::1]", "[2001:db8::1]"]),
    (4, [":1", ":8080", ":8443", ":65535"]),
    (1, ["/", "/", "/a", "/a/b", "/a/", "/a%20b", "//a", "/a@b:1"]),
    (4, ["?a=1", "?a=1&b=%26", "?", "?a=/?@:"]),
    (8, ["#a", "#", "#a?b/c", "#a#b"]),
]


def days(year, month, day):
    return (date(year, month, day) - EPOCH).days


FIRST_DAY, LAST_DAY = days(1, 1, 1), days(9999, 12, 31)

# ---- the numbers of a seed ----


def fnv(data):
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & M64
    return h


class Rng:
    def __init__(self, seed):
        self.state = seed

    def next(self):
        self.state = (self.state + 0x9E3779B97F4A7C15) & M64
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
        return z ^ (z >> 31)

    def below(self, n):
        return 0 if n == 0 else self.next() % n

    def between(self, lo, hi):
        if hi <= lo:
            return lo
        high = self.next()
        return lo + (high << 64 | self.next()) % (hi - lo + 1)

    def chance(self, num, den):
        return self.below(den) < num

    def pick(self, xs):
        return xs[self.below(len(xs))] if xs else None


def seed_for(base, name, index):
    rotated = (base << 17 | base >> 47) & M64
    return Rng(fnv(name.encode()) ^ rotated ^ (index * 0x9E3779B97F4A7C15 & M64)).next()


# ---- types ----


class Type:
    """`repeats`: a value of it may be taken again. `holds`: it can hold a value of a type that holds itself."""

    repeats = False
    recursive = False

    def inside(self, v):
        """The parts of a value, each with its type, in order."""
        return []

    def conforms(self, v):
        return all(t.conforms(x) for t, x in self.inside(v))

    def holds(self):
        return False


class Bool(Type):
    def fresh(self, d):
        return d.rng.chance(1, 2)

    def show(self, v):
        return "true" if v else "false"


class Int(Type):
    repeats = True
    count = "int"

    def fresh(self, d):
        return d.int()

    def show(self, v):
        return str(v)


class Range(Type):
    repeats = True
    count = "int"

    def __init__(self, lo, hi):
        self.lo, self.hi = lo, hi

    def fresh(self, d):
        return d.range(self.count, self.lo, self.hi)

    def conforms(self, v):
        return self.lo <= v <= self.hi

    def show(self, v):
        return str(v)


class Time(Type):
    """In nanoseconds."""

    repeats = True
    count = "time"

    def fresh(self, d):
        return d.time()

    def show(self, v):
        size, symbol = (10**9, "s") if v == 0 else next(u for u in reversed(UNITS) if v % u[0] == 0)
        return f"{v // size}{symbol}"


class Span(Range):
    """`lo..=hi` between two lengths of time."""

    count = "time"
    show = Time.show


class Date(Type):
    """In days from 1970-01-01."""

    repeats = True
    count = "date"

    def fresh(self, d):
        return d.date()

    def show(self, v):
        return f'date"{(EPOCH + timedelta(v)).isoformat()}"'


class Url(Type):
    repeats = True

    def fresh(self, d):
        return d.url()

    def show(self, v):
        return f'url"{v}"'


class Text(Type):
    repeats = True

    def fresh(self, d):
        return d.text()

    def show(self, v):
        out = '"'
        for c in v:
            escaped = {'"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t", "{": "\\{"}.get(c)
            control = ord(c) < 32 or 0x7F <= ord(c) < 0xA0 or c in "\u00a0\u1680\u2028\u2029\u202f\u205f\u3000"
            out += escaped or ("\\u{%X}" % ord(c) if control or "\u2000" <= c <= "\u200a" else c)
        return out + '"'


class Where(Type):
    repeats = True

    def __init__(self, of, claim):
        self.of, self.claim = of, claim

    def holds(self):
        return self.of.holds()

    def fresh(self, d):
        return d.part(self.of)

    def inside(self, v):
        return [(self.of, v)]

    def conforms(self, v):
        return self.of.conforms(v) and self.claim(v)

    def show(self, v):
        return self.of.show(v)


class Alias(Type):
    """A declared name for a type."""

    def __init__(self, of):
        self.of, self.repeats = of, of.repeats

    def holds(self):
        return self.of.holds()

    def fresh(self, d):
        return d.part(self.of)

    def inside(self, v):
        return [(self.of, v)]

    def show(self, v):
        return self.of.show(v)


class Option(Type):
    """`none` is `()`, `Some(x)` is `(x,)`."""

    def __init__(self, of):
        self.of = of

    def fresh(self, d):
        if d.left == 0 and self.holds() or d.rng.chance(1, 3):
            return ()
        return (d.part(self.of),)

    def inside(self, v):
        return [(self.of, x) for x in v]

    def holds(self):
        return self.of.holds()

    def show(self, v):
        return f"Some({self.of.show(v[0])})" if v else "none"


class Items(Type):
    def __init__(self, of):
        self.of = of

    def holds(self):
        return self.of.holds()

    def inside(self, v):
        return [(self.of, x) for x in v]


class List(Items):
    def fresh(self, d):
        return tuple(d.items(self, lambda: d.part(self.of)))

    def show(self, v):
        return "[" + ", ".join(self.of.show(x) for x in v) + "]"


class Set(Items):
    def fresh(self, d):
        return tuple(sorted(set(d.items(self, lambda: d.part(self.of)))))

    def show(self, v):
        return "Set(" + ", ".join(self.of.show(x) for x in v) + ")"


class Map(Type):
    """The entries, by ascending key."""

    def __init__(self, key, of):
        self.key, self.of = key, of

    def holds(self):
        return self.key.holds() or self.of.holds()

    def fresh(self, d):
        entries = {}
        for k, x in d.items(self, lambda: (d.part(self.key), d.part(self.of))):
            entries[k] = x
        return tuple(sorted(entries.items()))

    def inside(self, v):
        return [pair for k, x in v for pair in ((self.key, k), (self.of, x))]

    def show(self, v):
        return "Map(" + ", ".join(f"{self.key.show(k)} -> {self.of.show(x)}" for k, x in v) + ")"


class Tuple(Type):
    def __init__(self, *of):
        self.of = of

    def holds(self):
        return any(t.holds() for t in self.of)

    def fresh(self, d):
        return tuple([d.part(t) for t in self.of])

    def inside(self, v):
        return list(zip(self.of, v))

    def show(self, v):
        return "(" + ", ".join(t.show(x) for t, x in zip(self.of, v)) + ")"


def show_fields(name, fields, v):
    if not fields:
        return name
    parts = [("" if i == 0 else f"{n}: ") + t.show(x) for i, ((n, t), x) in enumerate(zip(fields, v))]
    return f"{name}({', '.join(parts)})"


class Record(Type):
    repeats = True

    def __init__(self, name, *fields):
        self.name, self.fields = name, list(fields)

    def holds(self):
        return self.recursive or any(t.holds() for _, t in self.fields)

    def fresh(self, d):
        return tuple(d.fields(self, self.fields))

    def inside(self, v):
        return [(t, x) for (_, t), x in zip(self.fields, v)]

    def show(self, v):
        return show_fields(self.name, self.fields, v)


class Sum(Type):
    """A value is the number of its variant, then its fields. `least`: the variants of the smallest values."""

    def __init__(self, *variants, recursive=False, least=()):
        self.variants, self.recursive, self.least = list(variants), recursive, least
        self.repeats = any(fields for _, fields in variants)

    def holds(self):
        return self.recursive or any(t.holds() for _, fields in self.variants for _, t in fields)

    def fresh(self, d):
        all_ = range(len(self.variants))
        tag = d.rng.pick(self.least if self.recursive and d.left == 0 else all_)
        return (tag, *d.fields(self, self.variants[tag][1]))

    def inside(self, v):
        return [(t, x) for (_, t), x in zip(self.variants[v[0]][1], v[1:])]

    def show(self, v):
        name, fields = self.variants[v[0]]
        return show_fields(name, fields, v[1:])


# ---- what a draw knows ----

WORD = "abcdefghijklmnopqrstuvwxyz0123456789-ABZ"
MIX = [
    *"aZ \t\n\r\0",
    *["é", "e", "\u0301", "ß", "İ", "Σ", "ς", "ǅ", "中", "😀", "👩", "\u200d", "\u3000", "\x85", "\xa0", "\u200b"],
    *["\u2028", "\ufeff", "\x7f", "\x01", '"', "'", "\\", "{", "}", "#", "-", "/", "%", "٣"],
]
SEPARATORS = [" ", ",", "\n", "-", ".", "/", ":", ", "]
UNITS = [
    *[(1, "ns"), (10**3, "us"), (10**6, "ms"), (10**9, "s"), (60 * 10**9, "min")],
    *[(3600 * 10**9, "h"), (86400 * 10**9, "d")],
]
EDGES = [1 << 7, 1 << 8, 1 << 15, 1 << 16, 1 << 31, 1 << 32, 1 << 53, 1 << 63, 1 << 64]


class Mentions:
    def __init__(self, ints, texts=(), consts=(), times=(), dates=(), urls=()):
        self.ints, self.texts, self.consts = sorted(set(ints)), sorted(set(texts)), consts
        self.urls = sorted(set(urls))
        self.counts = {"int": self.ints, "time": sorted(set(times)), "date": sorted(set(dates))}


class Under(Type):
    """A place with labels: what is in it stands under them."""

    def __init__(self, labels, of):
        self.labels, self.of = frozenset(labels.split()), of

    def holds(self):
        return self.of.holds()

    def conforms(self, v):
        return self.of.conforms(v)

    def show(self, v):
        return self.of.show(v)


def each(places, labels):
    """Every value at these places that a draw under `labels` knows, a value before its parts."""
    for t, v in places:
        if not isinstance(t, Under):
            yield t, v
            yield from each(t.inside(v), labels)
        elif t.labels <= labels:
            yield from each([(t.of, v)], labels)


class Draw:
    """The draws that belong together: the arguments of one call, one start world, one run, one set of parameters."""

    def __init__(self, rng, mentions, places=()):
        self.rng, self.mentions, self.places = rng, mentions, places
        self.drawn, self.left, self.deep, self.labels = [], NESTED, 0, frozenset()

    def sees(self, places):
        return each(places, self.labels)

    def before(self):
        """What was drawn a moment ago, as far as this place may know it."""
        return [(t, v) for t, v, labels in self.drawn if labels <= self.labels]

    def value(self, t):
        self.left, self.deep = NESTED, 0
        return self.part(t)

    def part(self, t):
        if isinstance(t, Under):
            around = self.labels
            self.labels = around | t.labels
            v = self.part(t.of)
            self.labels = around
            return v
        for _ in range(TRIES):
            v = None
            if t.repeats and (self.left == NESTED or not t.holds()):
                v = self.again(t)
            if v is None:
                v = t.fresh(self)
            elif isinstance(t, Record) and not self.rng.chance(1, 2):
                i = self.rng.below(len(t.fields))
                v = (*v[:i], *self.fields(t, t.fields[i : i + 1]), *v[i + 1 :])
            if t.conforms(v):
                if t.repeats:
                    self.drawn.append((t, v, self.labels))
                return v
        raise RuntimeError("no value")

    def fields(self, t, fields):
        """The fields of a value of `t`, one level further in where `t` holds itself."""
        around = self.left
        if t.recursive:
            self.left = max(self.left - 1, 0)
        out = [self.part(of) for _, of in fields]
        self.left = around
        return out

    def again(self, t):
        way = self.rng.below(8)
        if way > 4:
            return None
        if way == 4:
            return self.rng.pick([v for u, v in self.sees(self.mentions.consts) if u is t])
        there = [v for u, v in self.sees(self.places) if u is t]
        if there and way < 3:
            return self.rng.pick(there)
        drawn = [v for u, v in self.before() if u is t]
        if way < 2 or not drawn:
            return None
        return drawn[-1] if self.rng.chance(1, 2) else self.rng.pick(drawn)

    def items(self, t, one):
        if self.left == 0 and t.holds():
            return []
        n = self.size(MOST[min(self.deep + NESTED - self.left, 3)])
        self.deep += 1
        out = [one() for _ in range(n)]
        self.deep -= 1
        return out

    def size(self, most):
        way = self.rng.below(16)
        if way < 10:
            n = [0, 0, 1, 1, 1, 2, 2, 2, 3, 3][way]
        elif way < 13:
            n = 4 + self.rng.below(5)
        elif way == 13:
            n = 9 + self.rng.below(32)
        else:
            near = self.rng.pick([m for m in self.mentions.ints if 2 <= m <= most])
            n = 4 + self.rng.below(5) if near is None else near + self.rng.below(3) - 1
        return min(n, most)

    def known(self, count):
        first = [0, 0, 1, 2][self.rng.below(4)]
        for source in [first, (first + 1) % 3, (first + 2) % 3]:
            if source == 0:
                numbers = self.mentions.counts[count]
            else:
                values = self.sees(self.places) if source == 1 else self.before()
                numbers = [v for t, v in values if getattr(t, "count", None) == count]
            if numbers:
                return self.rng.pick(numbers)
        return None

    def near(self, count):
        n = self.known(count)
        if n is None:
            return None
        way = self.rng.below(8)
        if way == 0:
            other = self.known(count)
            n = n - other
        elif way == 1:
            n = n * self.rng.between(2, 50)
        elif way == 5:
            n = n - 1
        elif way > 5:
            n = n + 1
        return n if LEAST_INT <= n <= MOST_INT else None

    def of_bits(self, most):
        top = 1 << self.rng.below(most)
        return self.rng.between(top, 2 * top - 1)

    def magnitude(self):
        n = self.of_bits(63)
        return -n if self.rng.chance(1, 4) else n

    def int(self):
        way = self.rng.below(16)
        if way < 5:
            return self.rng.between(0, 10)
        if way < 7:
            return self.rng.between(-10, -1)
        if way == 7:
            return self.rng.between(11, 100)
        if way < 10:
            return self.magnitude()
        if way == 10:
            edge = self.rng.pick(EDGES) + self.rng.between(-1, 1)
            return -edge if self.rng.chance(1, 3) else edge
        n = self.near("int")
        return self.magnitude() if n is None else n

    def few(self):
        size, _ = self.rng.pick(UNITS)
        return size * self.rng.between(1, 60)

    def time(self):
        way = self.rng.below(16)
        if way < 2:
            return 0
        if way < 9:
            n = self.near("time")
            return self.few() if n is None else n
        if way < 14:
            return self.few()
        return -self.few() if way == 14 else self.magnitude()

    def url(self):
        if self.rng.below(16) < 5 and self.mentions.urls:
            return self.rng.pick(self.mentions.urls)
        parts = [part for odds, some in URL if odds == 1 or self.rng.chance(1, odds) for part in [self.rng.pick(some)]]
        return "".join(parts)

    def day(self):
        return self.rng.between(days(2020, 1, 1), days(2031, 12, 31))

    def near_date(self):
        n = self.known("date")
        if n is None:
            return None
        way = self.rng.below(8)
        if way < 2:
            away = self.rng.between(2, 400)
            n = n - away if way == 0 else n + away
        elif way == 5:
            n = n - 1
        elif way > 5:
            n = n + 1
        return n if FIRST_DAY <= n <= LAST_DAY else None

    def date(self):
        way = self.rng.below(16)
        if way < 7:
            n = self.near_date()
            return self.day() if n is None else n
        if way < 11:
            return self.day()
        if way < 13:
            return days(self.rng.between(1890, 2110), 3, 1) - self.rng.below(3)
        if way == 13:
            return days(self.rng.between(1890, 2110), 1, 1) - self.rng.below(2)
        if way == 14:
            year = self.rng.between(2020, 2031)
            return days(year, self.rng.between(1, 12), 1) - self.rng.below(2)
        return self.rng.between(FIRST_DAY, LAST_DAY)

    def range(self, count, lo, hi):
        way = self.rng.below(16)
        if way < 3:
            n = self.rng.pick([lo, hi, lo + 1, hi - 1])
        elif way < 7:
            n = self.near(count)
        elif way < 10:
            away = self.of_bits(max(1, min(126, (hi - lo).bit_length())))
            n = hi - away if hi <= 0 else max(lo, 0) + away
        else:
            n = self.rng.between(lo, hi)
        return n if n is not None and lo <= n <= hi else self.rng.between(lo, hi)

    def word(self):
        return "".join([self.rng.pick(WORD) for _ in range(1 + self.rng.below(8))])

    def text(self):
        way = self.rng.below(16)
        if way < 3:
            return self.word()
        if way < 5:
            return "".join([chr(32 + self.rng.below(95)) for _ in range(self.rng.below(13))])
        if way < 8:
            return "".join([self.rng.pick(MIX) for _ in range(self.rng.below(9))])
        if way == 8:
            return ""
        if way < 11:
            n = self.size(1000)
            word = self.word()
            return (word * n)[:n]
        if way < 14:
            between = None if self.rng.chance(1, 4) else self.rng.pick(self.mentions.texts)
            if between is None:
                between = self.rng.pick(SEPARATORS)
            words = ["" if self.rng.chance(1, 3) else self.word() for _ in range(1 + self.rng.below(4))]
            return between if len(words) == 1 else between.join(words)
        texts = [v for t, v in self.sees(self.places) if isinstance(t, Text)]
        near = self.rng.pick(texts or [v for t, v in self.before() if isinstance(t, Text)])
        if near is None:
            return self.word()
        way = self.rng.below(4)
        if way < 2:
            return "".join(c.swapcase() if c.isascii() and c.isalpha() else c for c in near)
        return near + self.rng.pick(" a0") if way == 2 else near[:-1]


# ---- the program ----

INT, TEXT, BOOL = Int(), Text(), Bool()
SMALL = Alias(Range(-3, 3))
NO = Alias(Range(1, 99999))
NAME = Alias(Where(TEXT, lambda t: 1 <= len(t) <= 6))
COLOUR = Sum(("Red", ()), ("Green", ()), ("Blue", ()))
TOKEN = Sum(("Word", [("text", NAME)]), ("Number", [("n", SMALL)]), ("Pair", [("a", COLOUR), ("b", COLOUR)]))
BOX = Record("Box", ("no", NO), ("label", NAME), ("tint", Option(COLOUR)))
TREE = Sum(("Leaf", [("no", NO)]), recursive=True, least=(0,))
TREE.variants.append(("Node", [("left", TREE), ("right", TREE)]))
CHAIN = Record("Chain", ("no", NO))
CHAIN.recursive = True
CHAIN.fields.append(("next", Option(CHAIN)))
ROSE = Record("Rose", ("no", NO))
ROSE.recursive = True
ROSE.fields.append(("kids", List(ROSE)))
FOLDER = Record("Folder", ("no", NO))
FOLDER.recursive = True
FOLDER.fields.append(("inside", Map(SMALL, FOLDER)))

HOUSE = (BOX, (40404, "house", ((2,),)))

STATES = [
    ("rows", Map(NO, BOX), ()),
    ("said", Option(TOKEN), ()),
    ("total", INT, 0),
    ("level", Range(0, 100), 0),
]
INITIAL = tuple(v for _, _, v in STATES)

RULES = {
    "put": [("no", NO), ("label", NAME)],
    "move": [("from", NO), ("to", BOX)],
    "say": [("token", TOKEN), ("n", INT)],
    "raise": [("by", Range(1, 30))],
}


def call(rule, w, a):
    """The world after a call, and its reply as it is shown."""
    rows, said, total, level = w
    if rule == "put":
        return (tuple(sorted({**dict(rows), a[0]: (a[0], a[1], ())}.items())), said, total, level), "Ok(())"
    if rule == "move":
        rows = {k: v for k, v in rows if k != a[0]}
        rows[a[1][0]] = a[1]
        return (tuple(sorted(rows.items())), said, total, level), "Ok(())"
    if rule == "say":
        return (rows, (a[0],), a[1], level), f"Ok({a[1]})"
    if level + a[0] > 90:
        return w, "Err(fail TooHigh)"
    return (rows, said, total, level + a[0]), f"Ok({level + a[0]})"


OF_SMALL, OF_NO, OF_NAME = {-3, 3}, {1, 99999}, {1, 6}
OF_TOKEN, OF_BOX = OF_NAME | OF_SMALL, OF_NO | OF_NAME

PROPERTIES = {
    "numbers": (
        [("a", INT), ("b", INT), ("c", Range(0, 1000000)), ("d", SMALL), ("e", Range(5, 8)), ("f", Range(-500, -20))],
        Mentions({0, 1000000, 5, 9, -500, -20} | OF_SMALL),
    ),
    "texts": ([("a", TEXT), ("b", TEXT), ("c", NAME)], Mentions(OF_NAME)),
    "collections": (
        [("xs", List(INT)), ("s", Set(SMALL)), ("m", Map(NO, TEXT)), ("deep", List(List(List(BOOL))))],
        Mentions({0} | OF_SMALL | OF_NO),
    ),
    "choices": (
        [("o", Option(INT)), ("p", Option(Option(BOOL))), ("q", Tuple(BOOL, SMALL)), ("c", COLOUR)],
        Mentions(OF_SMALL),
    ),
    "records": ([("a", BOX), ("b", BOX), ("c", List(BOX))], Mentions(OF_BOX)),
    "sums": ([("c", COLOUR), ("t", TOKEN), ("ts", List(TOKEN))], Mentions(OF_TOKEN)),
    "trees": ([("t", TREE), ("ts", List(TREE))], Mentions(OF_NO)),
    "chains": ([("c", CHAIN), ("cs", List(CHAIN))], Mentions(OF_NO)),
    "branches": ([("r", ROSE), ("f", FOLDER), ("rs", List(ROSE))], Mentions(OF_NO | OF_SMALL)),
    "near_what_is_mentioned": (
        [("n", INT), ("t", TEXT), ("p", Range(0, 100000)), ("b", BOX)],
        Mentions({4711, 9, 150, -150, 0, 100000, 40404} | OF_BOX, {"west wing", "house"}, [HOUSE]),
    ),
}

# A trace of any law here may start after calls of every rule, so a law mentions what all four are written with.
OF_RULES = OF_BOX | OF_TOKEN | {90, 1, 30, 0, 100}


def level(w, a):
    return w[3] <= 90


def numbered(w, a):
    return all(box[0] == no for no, box in w[0] if no == a[0])


# The laws that say of every world the rules reach what it is, in the order of the file: a start world of a law that
# traces a rule of the same module has to meet them.
UNDER = [("never_above_ninety", level), ("each_box_under_its_number", numbered)]

LAWS = {
    # Its rules, its other parameters, what it mentions.
    "of_every_rule": (["put", "move", "say", "raise"], [], Mentions(OF_RULES)),
    "of_a_box": (["put", "move"], [("no", NO), ("box", BOX), ("name", NAME)], Mentions(OF_RULES | {31337})),
    "never_above_ninety": (["raise"], [("by", INT)], Mentions(OF_RULES)),
    "each_box_under_its_number": (["put", "move"], [("no", NO)], Mentions(OF_RULES)),
}

MODULE = "draws"


def places(world):
    return [(t, v) for (_, t, _), v in zip(STATES, world)]


def world_lines(w):
    return [f"{MODULE}.{n} = {t.show(v)}" for (n, t, _), v in zip(STATES, w)]


def property_lines(name, run):
    params, mentions = PROPERTIES[name]
    d = Draw(Rng(seed_for(0, f"{MODULE}.{name}", run)), mentions)
    return [f"{n} = {t.show(d.value(t))}" for n, t in params] + world_lines(INITIAL)


def parameters(rng, mentions, law, worlds, calls):
    """One set: the call that led to one of the worlds is in reach, then that world."""
    params = LAWS[law][1]
    if not params:
        return []
    at = rng.below(len(worlds))
    reach = [(t, v) for (_, t), v in zip(RULES[calls[at - 1][0]], calls[at - 1][1])] if at else []
    d = Draw(rng, mentions, reach + places(worlds[at]))
    return [d.value(t) for _, t in params]


def lawful(rng, mentions, law):
    for attempt in range(WORLD_TRIES):
        own = Rng(rng.next())
        d = Draw(own, mentions, places(INITIAL))
        w = tuple([v if attempt > 0 and own.chance(1, 2) else d.value(t) for (_, t, _), v in zip(STATES, INITIAL)])
        # Asked until the first `false`: `all` draws no set after it.
        if all(holds(w, parameters(own, mentions, other, [w], [])) for other, holds in UNDER for _ in range(SETS)):
            return w
    return None


class Close:
    """What a close trace is about: some rules, and a few of the things that key the states ("Close traces")."""

    def __init__(self, rng, rules):
        self.rng, self.few = rng, []
        self.rules = [rule for rule in rules if rng.chance(1, 2)] or rules
        for rule, i in [(rule, i) for rule in rules for i in range(len(RULES[rule]))]:
            t = RULES[rule][i][1]
            known = [few for few in self.few if few["type"] is t]
            by = [s for s, (_, of, _) in enumerate(STATES) if (of.key if type(of) is Map else type(of) is Set and of.of) is t]
            if known:
                known[0]["at"].append((rule, i))
            elif by:
                self.few.append({"type": t, "states": by, "at": [(rule, i)], "known": []})
        for few in self.few:
            few["most"] = 1 + rng.below(3)

    def looks(self, world):
        for few in self.few:
            keys = [x[0] if type(STATES[s][1]) is Map else x for s in few["states"] for x in world[s]]
            while len(few["known"]) < few["most"]:
                others = [k for i, k in enumerate(keys) if k not in few["known"] and k not in keys[:i]]
                if not others:
                    break
                few["known"].append(self.rng.pick(others))

    def argument(self, d, rule, i, t):
        few = next((few for few in self.few if (rule, i) in few["at"] and few["known"]), None)
        if few and (len(few["known"]) == few["most"] or self.rng.chance(1, 2)):
            return self.rng.pick(few["known"])
        return d.value(t)


def drawn_call(rng, mentions, rules, world, close=None):
    """The rule and its arguments."""
    rule = rng.pick(rules)
    if close:
        close.looks(world)
    d = Draw(rng, mentions, places(world))
    return rule, [close.argument(d, rule, i, t) if close else d.value(t) for i, (_, t) in enumerate(RULES[rule])]


def is_close(index):
    return index % 4 >= 2


def law_lines(name, index, steps, prefix):
    rules, params, mentions = LAWS[name]
    rng = Rng(seed_for(0, f"{MODULE}.{name}", index))
    w = lawful(rng, mentions, name) if index % 2 else None

    def event(rules, close=None):
        nonlocal w
        rule, args = drawn_call(rng, mentions, rules, w, close)
        w, reply = call(rule, w, args)
        return rule, args, reply

    if w is None:
        w = INITIAL
        for _ in range(rng.below(prefix + 1)):
            event(list(RULES))
    worlds, calls = [w], []
    close = Close(rng, rules) if is_close(index) else None
    for _ in range(steps):
        calls.append(event(close.rules if close else rules, close))
        worlds.append(w)
    lines = [f"{show_fields(f'{MODULE}.{r}', RULES[r], a)} -> {reply}" for r, a, reply in calls]
    lines += world_lines(w)
    for _ in range(SETS if params else 1):
        values = parameters(rng, mentions, name, worlds, calls)
        lines += [f"{n} = {t.show(v)}" for (n, t), v in zip(params, values)]
    return lines


def main():
    if sys.argv[1:] == ["digests"]:
        for name in PROPERTIES:
            lines = [l for run in range(RUNS) for l in property_lines(name, run)]
            print(f"{MODULE}.{name}\t{fnv(''.join(l + chr(10) for l in lines).encode()):016x}")
        for name in LAWS:
            lines = [l for i in range(TRACES) for l in law_lines(name, i, STEPS, PREFIX)]
            print(f"{MODULE}.{name}\t{fnv(''.join(l + chr(10) for l in lines).encode()):016x}")
    elif sys.argv[1:] == ["lines"]:
        for name in PROPERTIES:
            for run in range(4):
                print(f"# {MODULE}.{name}, run {run}", *property_lines(name, run)[: -len(STATES)], sep="\n")
        for name in LAWS:
            for i in range(4):
                print(f"# {MODULE}.{name}, trace {i}", *law_lines(name, i, 4, 3), sep="\n")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
