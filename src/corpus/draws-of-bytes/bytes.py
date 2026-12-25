#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 bytes.py digests > digests.tsv     the digest of every check at the default settings
    python3 bytes.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import MOST, NESTED, List, Map, Mentions, Range, Record, Type


class Bytes(Type):
    repeats = True

    def fresh(self, d):
        size = d.size(MOST[min(d.deep + NESTED - d.left, 3)])
        way = d.rng.below(8)
        return bytes([0 if way == 0 else 255 if way == 1 else d.rng.below(256) for _ in range(size)])

    def show(self, v):
        marks = {ord('"'): '\\"', ord("\\"): "\\\\", ord("\n"): "\\n", ord("\t"): "\\t"}
        return 'b"' + "".join(marks.get(b) or (chr(b) if 32 <= b < 127 else f"\\x{b:02x}") for b in v) + '"'


class Sized(Bytes):
    """`Bytes[lo..=hi]`, and `Bytes[n]`."""

    def __init__(self, lo, hi):
        self.lo, self.hi = lo, hi

    def fresh(self, d):
        b = d.part(BYTES)
        way = d.rng.below(8)
        size = self.lo if way == 0 else self.hi if way == 1 else min(max(len(b), self.lo), self.hi)
        if size <= len(b):
            return b[:size]
        more = bytes([d.rng.below(256) for _ in range(1 + d.rng.below(8))])
        return (b + more * size)[:size]

    def inside(self, v):
        return [(BYTES, v)]

    def conforms(self, v):
        return self.lo <= len(v) <= self.hi


BYTES, NO, SEAL, FEW = Bytes(), Range(1, 3), Sized(4, 4), Sized(2, 6)
CHUNK = Record("Chunk", ("no", NO), ("body", BYTES), ("seal", SEAL))

vectors.MODULE = "draws"
vectors.STATES = [("chunks", Map(NO, CHUNK), ()), ("sent", List(BYTES), ())]
vectors.INITIAL = ((), ())
vectors.RULES = {
    "cut": [("no", NO), ("body", BYTES), ("seal", SEAL)],
    "send": [("no", NO), ("seal", SEAL)],
}


def call(rule, w, a):
    chunks, sent = dict(w[0]), w[1]
    if rule == "cut":
        if a[0] in chunks:
            return w, "Err(fail Taken)"
        chunks[a[0]] = (a[0], a[1], a[2])
    else:
        if a[0] not in chunks or chunks[a[0]][2] != a[1]:
            return w, "Err(fail NotFound)"
        sent = (*sent, chunks.pop(a[0])[1])
    return (tuple(sorted(chunks.items())), sent), "Ok(())"


vectors.call = call
vectors.UNDER = [("a_seal_has_four", lambda w, _: all(len(seal) == 4 for _, (_, _, seal) in w[0]))]
vectors.PROPERTIES = {
    "bytes_are_themselves": ([("a", BYTES), ("b", BYTES)], Mentions(())),
    "of_a_size": ([("four", SEAL), ("few", FEW), ("one", CHUNK)], Mentions({1, 2, 3, 4, 6})),
}
vectors.LAWS = {
    "a_seal_has_four": (["cut", "send"], [], Mentions({1, 3, 4})),
    "what_is_sent_was_there": (["send"], [], Mentions({1, 3})),
}

if __name__ == "__main__":
    vectors.main()
