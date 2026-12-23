#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 labels.py digests > digests.tsv     the digest of every check at the default settings
    python3 labels.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Alias, Int, List, Map, Mentions, Range, Record, Sum, Text, Under, Where

INT, TEXT, ID = Int(), Text(), Range(1, 5)
SIX = Where(TEXT, lambda t: len(t) <= 6)


def pii(t):
    return Under("pii", t)


def secret(t):
    return Under("secret", t)


# A type with a label puts it on every place that names it.
PIN = secret(Alias(SIX))
CONTACT = pii(Record("Contact", ("mail", TEXT), ("no", INT)))
CODE = secret(Alias(INT))
DOOR = Sum(("Shut", [("code", CODE)]), ("Open", [("by", TEXT), ("floor", INT)]))
USER = Record("User", ("name", TEXT), ("mail", pii(TEXT)), ("pin", PIN), ("visits", INT))

vectors.MODULE = "draws"
vectors.STATES = [
    ("users", Map(ID, USER), ()),
    ("last", secret(TEXT), "none"),
    ("seen", pii(List(INT)), ()),
    ("door", DOOR, (1, "nobody", 0)),
    ("tally", INT, 0),
]
vectors.INITIAL = tuple(v for _, _, v in vectors.STATES)
vectors.RULES = {
    "join": [("id", ID), ("name", TEXT), ("mail", pii(TEXT)), ("pin", PIN)],
    "visit": [("id", ID), ("n", INT)],
    "shut": [("code", secret(INT)), ("who", pii(INT))],
    "open": [("by", TEXT), ("floor", INT)],
}


def call(rule, w, a):
    users, last, seen, door, tally = dict(w[0]), *w[1:]
    if rule == "join":
        if a[0] in users:
            return w, "Err(fail Taken)"
        users[a[0]] = (a[1], a[2], a[3], 0)
        last = a[3]
    elif rule == "visit":
        if a[0] not in users:
            return w, "Err(fail NotFound)"
        users[a[0]] = (*users[a[0]][:3], a[1])
        tally = a[1]
    elif rule == "shut":
        door, seen = (0, a[0]), (*seen, a[1])
    else:
        door = (1, a[0], a[1])
    return (tuple(sorted(users.items())), last, seen, door, tally), "Ok(())"


vectors.call = call
vectors.UNDER = []
# A user's visits begin at 0; the states begin with 0, "none" and "nobody".
OF_ID, OF_USER = {1, 5}, {6, 0}
vectors.PROPERTIES = {
    "of_texts": (
        [("a", secret(TEXT)), ("b", TEXT), ("c", pii(TEXT)), ("d", pii(secret(TEXT))), ("e", TEXT)],
        Mentions(()),
    ),
    "of_numbers": (
        [("a", pii(INT)), ("b", INT), ("c", secret(INT)), ("d", Range(0, 1000000)), ("e", pii(secret(INT)))],
        Mentions({0, 1000000}),
    ),
    "of_what_holds_them": (
        [("u", USER), ("v", USER), ("t", TEXT), ("n", INT), ("us", List(USER)), ("p", pii(USER)), ("s", PIN)],
        Mentions(OF_USER),
    ),
    "of_constants": (
        [("c", CONTACT), ("d", DOOR), ("n", INT), ("t", TEXT), ("e", DOOR)],
        Mentions({555001, 271828}, {"a at b"}, [(CONTACT, ("a at b", 555001)), (DOOR, (0, 271828))]),
    ),
}
OF_RULES = Mentions(OF_ID | OF_USER, {"none", "nobody"})
vectors.LAWS = {
    "of_a_user": (
        ["join", "visit"],
        [("pin", secret(TEXT)), ("name", TEXT), ("mail", pii(TEXT)), ("n", INT), ("u", USER)],
        OF_RULES,
    ),
    "of_a_door": (
        ["shut", "open"],
        [("n", INT), ("d", DOOR), ("code", secret(INT)), ("who", pii(INT)), ("by", TEXT)],
        OF_RULES,
    ),
    "nobody_is_lost": (["join", "visit"], [], OF_RULES),
}

if __name__ == "__main__":
    vectors.main()
