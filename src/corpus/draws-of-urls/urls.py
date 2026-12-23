#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 urls.py digests > digests.tsv     the digest of every check at the default settings
    python3 urls.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Int, List, Mentions, Record, Text, Url

URL, TEXT = Url(), Text()
HOOK = Record("Hook", ("to", URL), ("seen", Int()))
HOME, LOCAL = "https://hooks.example.com/shop/1", "http://localhost/"

vectors.MODULE = "draws"
vectors.STATES = [("hooks", List(HOOK), ())]
vectors.INITIAL = ((),)
vectors.RULES = {"add": [("to", URL)]}
vectors.UNDER = []
vectors.PROPERTIES = {
    "one": ([("u", URL), ("t", TEXT)], Mentions(())),
    "one_that_is_known": ([("u", URL), ("h", HOOK)], Mentions((0,), consts=[(URL, HOME)], urls={HOME})),
}
vectors.LAWS = {
    "nobody_is_forgotten": (["add"], [("u", URL)], Mentions((0,), consts=[(URL, HOME)], urls={HOME, LOCAL})),
}


def call(rule, w, a):
    return ((w[0] if a[0] == LOCAL else (*w[0], (a[0], 0))),), "Ok(())"


vectors.call = call

if __name__ == "__main__":
    vectors.main()
