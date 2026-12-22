#!/usr/bin/env python3
"""Writes patterns.tsv: random patterns of the core dialect, texts, and whether Python's `re` says the pattern takes the
whole text. `tests/patterns.rs` asks the automaton the same.

    python3 patterns.py > patterns.tsv
"""
import random
import re

ALPHABET = "ab0_- .\n\té中😀İ"
ASCII = {"d": "09", "w": "ab0_", "s": " \t\n"}


class Pattern:
    """A pattern in the dialect and in Python's, and how to make a text it may take."""

    def __init__(self, text, python, make, atom=False):
        self.text, self.python, self.make, self.atom = text, python, make, atom

    def grouped(self):
        if self.atom:
            return self.text, self.python
        return f"({self.text})", f"(?:{self.python})"


def char(r, c):
    plain = c not in "\\.[](){}*+?|^$"
    if c in "\n\t" and r.random() < 0.7:
        text = {"\n": "\\n", "\t": "\\t"}[c]
    elif ord(c) > 127 and r.random() < 0.3:
        text = "\\u{%X}" % ord(c)
    else:
        text = c if plain else "\\" + c
    return Pattern(text, re.escape(c), lambda r: c, True)


def one(r):
    kind = r.random()
    if kind < 0.55:
        return char(r, r.choice(ALPHABET))
    if kind < 0.65:
        return Pattern(".", ".", lambda r: r.choice(ALPHABET), True)
    if kind < 0.75:
        k = r.choice("dws")
        return Pattern("\\" + k, "\\" + k, lambda r: r.choice(ASCII[k]), True)
    not_ = "^" if r.random() < 0.3 else ""
    ours, theirs, inside = "", "", ""
    for _ in range(r.randint(1, 3)):
        what = r.random()
        if what < 0.2:
            k = r.choice("dws")
            ours, theirs, inside = ours + "\\" + k, theirs + "\\" + k, inside + ASCII[k]
        elif what < 0.45:
            lo, hi = sorted(r.sample("abcxyz059é中", 2))
            ours, theirs, inside = f"{ours}{lo}-{hi}", f"{theirs}{lo}-{hi}", inside + lo + hi
        else:
            c = r.choice(ALPHABET)
            special = c in "\\]^-["
            ours += "\\" + c if special else c
            theirs += "\\" + c if special else c
            inside += c
    return Pattern(f"[{not_}{ours}]", f"[{not_}{theirs}]", lambda r: r.choice(inside + ALPHABET), True)


def pattern(r, depth):
    kind = r.random()
    if depth == 0 or kind < 0.3:
        if r.random() < 0.06:
            return Pattern("^", r"\A", lambda r: "", True)
        if r.random() < 0.06:
            return Pattern("$", r"\Z", lambda r: "", True)
        return one(r)
    if kind < 0.6:
        items = [pattern(r, depth - 1) for _ in range(r.randint(0, 3))]
        ours = "".join(i.grouped()[0] if "|" in i.text and not i.atom else i.text for i in items)
        theirs = "".join(i.grouped()[1] if "|" in i.python and not i.atom else i.python for i in items)
        return Pattern(ours, theirs, lambda r: "".join(i.make(r) for i in items))
    if kind < 0.78:
        ways = [pattern(r, depth - 1) for _ in range(r.randint(2, 3))]
        return Pattern(
            "|".join(w.text for w in ways), "|".join(w.python for w in ways), lambda r: r.choice(ways).make(r)
        )
    of = pattern(r, depth - 1)
    if of.text in "^$":
        return of
    lo, hi = r.choice([(0, 1), (0, None), (1, None), (2, 2), (1, 3), (0, 2), (2, None)])
    sign = {(0, 1): "?", (0, None): "*", (1, None): "+"}.get((lo, hi))
    if sign is None:
        sign = "{%d}" % lo if lo == hi else "{%d,%s}" % (lo, "" if hi is None else hi)
    ours, theirs = of.grouped()
    most = lo + 2 if hi is None else hi
    return Pattern(ours + sign, theirs + sign, lambda r: "".join(of.make(r) for _ in range(r.randint(lo, most))))


def shown(t):
    return "".join(c if c.isprintable() and c != "\\" and c != "\t" else "\\u{%X}" % ord(c) for c in t)


def main():
    r = random.Random(20261222)
    seen = set()
    while len(seen) < 300:
        p = pattern(r, 3)
        if p.text in seen or len(p.text) > 40:
            continue
        seen.add(p.text)
        compiled = re.compile(p.python, re.ASCII)
        texts = {""}
        for _ in range(40):
            t = p.make(r)
            how = r.random()
            if how < 0.25 and t:
                i = r.randrange(len(t))
                t = t[:i] + t[i + 1 :]
            elif how < 0.5:
                i = r.randint(0, len(t))
                t = t[:i] + r.choice(ALPHABET) + t[i:]
            elif how < 0.6:
                t = "".join(r.choice(ALPHABET) for _ in range(r.randint(1, 4)))
            if len(t) <= 12:
                texts.add(t)
        for t in sorted(texts)[:16]:
            print(f"{shown(p.text)}\t{shown(t)}\t{'yes' if compiled.fullmatch(t) else 'no'}")


main()
