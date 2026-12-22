#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 times.py digests > digests.tsv     the digest of every check at the default settings
    python3 times.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Alias, Int, List, Mentions, Record, Span, Time

MS, S, MIN, H = 10**6, 10**9, 60 * 10**9, 3600 * 10**9
DAY = 24 * H

INT, TIME = Int(), Time()
WAIT = Alias(Span(0, H))
JOB = Record("Job", ("at", TIME), ("wait", WAIT), ("tries", INT))

OF_WAIT = {0, H}

vectors.MODULE = "draws"
vectors.STATES = [("next", TIME, 0), ("waits", List(WAIT), ()), ("tries", INT, 0)]
vectors.INITIAL = (0, (), 0)
vectors.RULES = {"plan": [("at", TIME), ("wait", WAIT), ("n", INT)]}
vectors.UNDER = []
vectors.PROPERTIES = {
    "lengths": (
        [("a", TIME), ("b", TIME), ("c", WAIT), ("d", Span(-5 * MIN, 5 * MIN - 1)), ("e", Span(10 * MS, 11 * MS))],
        Mentions((), times=OF_WAIT | {-5 * MIN, 5 * MIN, 10 * MS, 11 * MS}),
    ),
    "jobs": ([("a", JOB), ("b", JOB), ("xs", List(JOB))], Mentions((), times=OF_WAIT)),
    "near_a_deadline": (
        [("t", TIME), ("n", INT), ("w", WAIT)],
        Mentions({4711}, consts=[(TIME, DAY)], times=OF_WAIT | {10 * MIN, 90 * S, -90 * S, DAY}),
    ),
}
vectors.LAWS = {
    "of_what_is_planned": (
        ["plan"],
        [("other", TIME), ("wait", WAIT), ("n", INT)],
        Mentions({0}, times=OF_WAIT | {250 * MS}),
    ),
}


def call(rule, w, a):
    return (a[0], (*w[1], a[1]), a[2]), "Ok(())"


vectors.call = call

if __name__ == "__main__":
    vectors.main()
