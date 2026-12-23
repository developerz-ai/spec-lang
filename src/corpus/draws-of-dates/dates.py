#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.
Its calendar is Python's.

    python3 dates.py digests > digests.tsv     the digest of every check at the default settings
    python3 dates.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Date, Int, List, Mentions, Record, days

INT, DATE = Int(), Date()
STAY = Record("Stay", ("from", DATE), ("to", DATE))
OPENED = days(2026, 12, 23)

vectors.MODULE = "draws"
vectors.STATES = [("stays", List(STAY), ()), ("nights", INT, 0)]
vectors.INITIAL = ((), 0)
vectors.RULES = {"book": [("from", DATE), ("nights_booked", INT)]}
vectors.UNDER = []
vectors.PROPERTIES = {
    "days": ([("a", DATE), ("b", DATE), ("n", INT)], Mentions({2026}, dates={days(2024, 2, 29)})),
    "one_that_is_near": ([("day", DATE), ("stay", STAY)], Mentions((), consts=[(DATE, OPENED)], dates={OPENED})),
}
vectors.LAWS = {
    "of_what_is_booked": (
        ["book"],
        [("day", DATE), ("n", INT)],
        Mentions({0, 1000}, dates={days(9000, 1, 1), days(2100, 2, 28)}),
    ),
}


def call(rule, w, a):
    start, nights = a
    if 0 < nights < 1000 and start < days(9000, 1, 1):
        return ((*w[0], (start, start + nights)), w[1] + nights), "Ok(())"
    return w, "Ok(())"


vectors.call = call

if __name__ == "__main__":
    vectors.main()
