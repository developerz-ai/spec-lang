#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.
A pattern becomes its table by derivatives, which no side does.

    python3 patterns.py digests > digests.tsv     the digest of every check at the default settings
    python3 patterns.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import re
import sys
from functools import cache
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import MIX, TEXT, Alias, List, Mentions, Record, Type

# ---- patterns as sets of texts ----
#
# ("in", ranges) one character, ("then", a, b), ("or", some), ("and", some), ("not", a), ("many", a) any number of times.

LAST = 0x10FFFF
CHARACTERS = ((0, 0xD7FF), (0xE000, LAST))
NONE, EMPTY = ("in", ()), ("many", ("in", ()))


def but(ranges):
    """The characters that are in none of these ranges."""
    out = []
    for lo, hi in CHARACTERS:
        for a, b in sorted(ranges):
            if lo <= hi and a <= hi and b >= lo:
                if lo < a:
                    out.append((lo, a - 1))
                lo = max(lo, b + 1)
        if lo <= hi:
            out.append((lo, hi))
    return tuple(out)


def then(a, b):
    if NONE in (a, b):
        return NONE
    if a == EMPTY:
        return b
    if b == EMPTY:
        return a
    return then(a[1], then(a[2], b)) if a[0] == "then" else ("then", a, b)


def some(kind, parts):
    parts = {y for x in parts for y in (x[1] if x[0] == kind else [x])}
    if kind == "or":
        parts.discard(NONE)
    elif NONE in parts:
        return NONE
    if not parts:
        return NONE
    return parts.pop() if len(parts) == 1 else (kind, frozenset(parts))


@cache
def ends(r):
    """Whether the empty text is one of them."""
    match r:
        case ("in", _):
            return False
        case ("then", a, b):
            return ends(a) and ends(b)
        case ("or", parts):
            return any(map(ends, parts))
        case ("and", parts):
            return all(map(ends, parts))
        case ("not", a):
            return not ends(a)
    return True


@cache
def after(r, c):
    """What may stand behind the character `c`."""
    match r:
        case ("in", ranges):
            return EMPTY if any(lo <= c <= hi for lo, hi in ranges) else NONE
        case ("then", a, b):
            first = then(after(a, c), b)
            return some("or", [first, after(b, c)]) if ends(a) else first
        case ("not", a):
            return ("not", after(a, c))
        case ("many", a):
            return then(after(a, c), r)
    return some(r[0], [after(x, c) for x in r[1]])


CLASS = {"d": [(48, 57)], "w": [(48, 57), (65, 90), (95, 95), (97, 122)], "s": [(9, 13), (32, 32)]}
SIGNS = re.compile(r"\\(?:u\{[0-9A-F]+\}|.)|\{\d+(?:,\d*)?\}|\[\^|.", re.S)


def read(text):
    signs = SIGNS.findall(text)
    at = 0

    def one(sign):
        if sign[0] != "\\":
            return [(ord(sign), ord(sign))]
        if sign[1] in CLASS:
            return CLASS[sign[1]]
        c = int(sign[3:-1], 16) if sign[1] == "u" else ord({"n": "\n", "t": "\t", "r": "\r"}.get(sign[1], sign[1]))
        return [(c, c)]

    def choice():
        nonlocal at
        ways = [row()]
        while at < len(signs) and signs[at] == "|":
            at += 1
            ways.append(row())
        return some("or", ways)

    def row():
        nonlocal at
        out = EMPTY
        while at < len(signs) and signs[at] not in "|)":
            item = repeated(atom())
            out = then(out, item)
        return out

    def atom():
        nonlocal at
        sign = signs[at]
        at += 1
        if sign == "(":
            inside = choice()
            at += 1
            return inside
        if sign == ".":
            return ("in", but([(10, 10)]))
        if sign not in ("[", "[^"):
            return ("in", tuple(one(sign)))
        ranges = []
        while signs[at] != "]":
            if signs[at + 1] == "-" and signs[at + 2] != "]":
                ranges.append((one(signs[at])[0][0], one(signs[at + 2])[0][0]))
                at += 3
            else:
                ranges += one(signs[at])
                at += 1
        at += 1
        return ("in", but(ranges) if sign == "[^" else but(but(ranges)))

    def repeated(item):
        nonlocal at
        sign = signs[at] if at < len(signs) else ""
        lo, hi = {"*": (0, None), "+": (1, None), "?": (0, 1)}.get(sign, (1, 1))
        if sign[:1] == "{":
            lo, _, most = sign[1:-1].partition(",")
            lo, hi = int(lo), None if sign[-2] == "," else int(most or lo)
        elif (lo, hi) == (1, 1):
            return item
        at += 1
        out = ("many", item) if hi is None else EMPTY
        for _ in range(0 if hi is None else hi - lo):
            out = some("or", [EMPTY, then(item, out)])
        for _ in range(lo):
            out = then(item, out)
        return out

    return choice()


# ---- the table of a set of texts ----


class Table:
    """The fewest states and classes; a class is ranges of characters."""

    def __init__(self, r):
        cuts = sorted({0, 0xD800, 0xE000, LAST + 1} | {c for lo, hi in ranges_in(r) for c in (lo, hi + 1)})
        pieces = [(lo, hi - 1) for lo, hi in zip(cuts, cuts[1:]) if lo != 0xD800]
        states, rows = [r], []
        while len(rows) < len(states):
            row = [after(states[len(rows)], lo) for lo, _ in pieces]
            for to in row:
                if to not in states:
                    states.append(to)
            rows.append([states.index(to) for to in row])
        # Two states are one until something tells them apart.
        group = [int(ends(s)) for s in states]
        while True:
            seen = {}
            finer = [seen.setdefault((group[i], *[group[to] for to in row]), len(seen)) for i, row in enumerate(rows)]
            if len(seen) == len(set(group)):
                break
            group = finer
        dead = {g for g, row, s in zip(group, rows, states) if not ends(s) and {group[to] for to in row} == {g}}
        columns = {}
        for piece, *column in zip(pieces, *[[group[to] for to in row] for row in rows]):
            if set(column) - dead:
                columns.setdefault(tuple(column), []).append(piece)
        self.classes = [joined(ranges) for ranges in columns.values()]
        self.first = group[0]
        self.next = {g: [column[i] for column in columns] for i, g in enumerate(group)}
        self.accept = {g for g, s in zip(group, states) if ends(s)}

    @cache
    def can_end(self, left, state):
        """Whether a text can end after exactly `left` more characters."""
        if left == 0:
            return state in self.accept
        for shorter in range(left % 200, left, 200):
            self.can_end(shorter, state)
        return any(self.can_end(left - 1, to) for to in set(self.next[state]))

    def takes(self, text):
        state = self.first
        for c in text:
            found = [i for i, ranges in enumerate(self.classes) if any(lo <= ord(c) <= hi for lo, hi in ranges)]
            if not found:
                return False
            state = self.next[state][found[0]]
        return state in self.accept


def ranges_in(r):
    if r[0] == "in":
        return list(r[1])
    parts = r[1] if isinstance(r[1], frozenset) else r[1:]
    return [x for part in parts for x in ranges_in(part)]


def joined(ranges):
    out = []
    for lo, hi in ranges:
        if out and out[-1][1] + 1 == lo:
            out[-1] = (out[-1][0], hi)
        else:
            out.append((lo, hi))
    return out


class Fits(Type):
    """`Text[lo..=hi] where` patterns, and `claim` where there is more to it."""

    repeats = True

    def __init__(self, of, texts, lo=0, hi=None, claim=lambda t: True):
        self.of, self.table, self.claim = of, Table(texts), claim
        # A text with as many characters as there are states has been in one of them twice: there is always a longer one.
        states = len(self.table.next)
        size = lambda sizes: [n for n in sizes if self.table.can_end(n, self.table.first)]
        self.least = size(range(lo, lo + states))[0]
        longest = None if size(range(states, 2 * states)) else size(range(states))[-1]
        self.most = min([n for n in (hi, longest) if n is not None], default=None)

    def inside(self, v):
        return [(self.of, v)]

    def conforms(self, v):
        return self.fits(v) and self.claim(v)

    def show(self, v):
        return TEXT.show(v)

    def fits(self, t):
        return self.least <= len(t) and (self.most is None or len(t) <= self.most) and self.table.takes(t)

    def fresh(self, d):
        way = d.rng.below(16)
        known = []
        if way < 3:
            known = d.mentions.texts
        elif way == 3:
            known = [v for t, v in d.sees(d.places) if t is TEXT]
        elif way == 4:
            known = [v for t, v in d.before() if t is TEXT]
        t = d.rng.pick([t for t in known if self.fits(t)])
        return self.walk(d) if t is None else t

    def walk(self, d):
        cap = max(1000, self.least)
        most = cap if self.most is None else min(self.most, cap)
        way = d.rng.below(8)
        if way == 0:
            size = self.least
        elif way == 1 and self.most is not None:
            size = most
        else:
            size = d.size(most)
            if size < self.least:
                size = min(size + self.least, most)
        state, out = self.table.first, ""
        while not self.table.can_end(size, state):
            size -= 1
        plain = d.rng.chance(1, 2)
        for left in reversed(range(size)):
            row = self.table.next[state]
            way = d.rng.pick([i for i, to in enumerate(row) if self.table.can_end(left, to)])
            out += character(d.rng, self.table.classes[way], plain)
            state = row[way]
        return out


def character(rng, ranges, plain):
    way = 3 if plain else rng.below(4)
    of = {2: MIX, 3: [chr(c) for c in range(32, 127)]}.get(way, [])
    c = rng.pick([c for c in of if any(lo <= ord(c) <= hi for lo, hi in ranges)])
    if c is not None:
        return c
    lo, hi = rng.pick(ranges)
    if way == 0:
        return chr(lo if rng.chance(1, 2) else hi)
    return chr(lo + rng.below(hi - lo + 1))


# ---- the program ----


class Len(Type):
    """`Text[lo..=hi]`, which no value here is drawn at alone."""

    def inside(self, v):
        return [(TEXT, v)]


ADDRESS = read("[a-z0-9-]+")
SLUG = Alias(Fits(TEXT, ADDRESS))
EMAIL = Alias(Fits(Len(), read("[^@ ]+@[^@ ]+"), 3, 254))
MONTH = Alias(Fits(TEXT, read(r"\d{4}-(0[1-9]|1[0-2])")))
WORD = Alias(Fits(TEXT, read("(true|false|null)?")))
ANY = Alias(Fits(Len(), read(r"(.|\n)*"), 0, 12))
INSIDE = some("and", [ADDRESS, ("not", read("-.*|.*-")), read(".{2,}")])
NAME = Alias(Fits(SLUG, INSIDE, claim=lambda t: t != "admin"))
USER = Record("User", ("name", NAME), ("mail", EMAIL))
ROOT = (NAME, "root")

class Regex(Type):
    """One of the patterns that the program writes, each once, ascending."""

    ALL = sorted(set(re.findall(r're"(.*?)"', Path(__file__).with_name("draws.slg").read_text())))

    def fresh(self, d):
        return d.rng.pick(self.ALL)

    def show(self, v):
        return f're"{v}"'


vectors.MODULE = "draws"
vectors.STATES = [("users", List(USER), ())]
vectors.INITIAL = ((),)
vectors.RULES = {"join": [("name", NAME), ("mail", EMAIL)]}
vectors.UNDER = []
vectors.PROPERTIES = {
    "one": ([("a", SLUG), ("b", EMAIL), ("c", MONTH)], Mentions({0, 7}, {"@"})),
    "of_few": ([("a", WORD), ("b", WORD), ("c", ANY)], Mentions({5, 12})),
    "near_what_is_known": (
        [("t", TEXT), ("a", SLUG), ("b", SLUG), ("u", USER)],
        Mentions((), {"on-the-way", "On The Way", "admin", "root"}, consts=[ROOT]),
    ),
    "one_of_those_written": ([("r", Regex()), ("others", List(Regex())), ("s", SLUG)], Mentions(())),
}
vectors.LAWS = {
    "nobody_is_forgotten": (["join"], [("a", NAME)], Mentions((), {"admin", "root", "nobody"}, consts=[ROOT])),
}


def call(rule, w, a):
    return ((w[0] if a[0] == "nobody" else (*w[0], tuple(a))),), "Ok(())"


vectors.call = call

if __name__ == "__main__":
    vectors.main()
