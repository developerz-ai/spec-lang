#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 given.py digests > digests.tsv     the digest of every check at the default settings
    python3 given.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Alias, Int, Map, Mentions, Range, Text

INT, TEXT, SEAT = Int(), Text(), Alias(Range(1, 4))

vectors.MODULE = "draws"
vectors.STATES = [("held", Map(SEAT, TEXT), ()), ("sold", INT, 0)]
vectors.INITIAL = ((), 0)
vectors.RULES = {"hold": [("seat", SEAT), ("who", TEXT)], "release": [("seat", SEAT)], "sell": [("n", INT)]}


def call(rule, w, a):
    held, sold = dict(w[0]), w[1]
    if rule == "hold":
        if a[0] in held:
            return w, "Err(fail Taken)"
        held[a[0]] = a[1]
    elif rule == "release":
        held.pop(a[0], None)
    else:
        sold += a[0] % 1000
    return (tuple(sorted(held.items())), sold), "Ok(())"


vectors.call = call
# 0 is what `sold` begins with.
OF_SEAT = {0, 1, 4}
vectors.PROPERTIES = {}
vectors.LAWS = {
    # Without the rules that are not traced: no calls lead to a start.
    "who_sits_stays": (
        ["hold", "sell"],
        [("seat", SEAT), ("who", TEXT)],
        Mentions(OF_SEAT | {1000, 3, 7123, 123}, {"north side", "bo"}),
    ),
    "an_empty_seat_was_released": (["hold", "release"], [], Mentions(OF_SEAT | {2, 400}, {"eve"})),
    "nobody_is_twice": (["hold", "release"], [], Mentions(OF_SEAT | {1000})),
}
# The end of `two_are_held`, and the world that is written.
GIVEN = {
    "who_sits_stays": (((1, "north side"), (3, "bo")), 123),
    "an_empty_seat_was_released": (((2, "eve"),), 400),
}
vectors.UNDER = [("nobody_is_twice", lambda w, _: len(w[0]) <= 4)]
of_any_start = vectors.law_lines


def law_lines(name, index, steps, prefix):
    """A trace from a `@given`: the seed's first number is for the first call."""
    if name not in GIVEN:
        return of_any_start(name, index, steps, prefix)
    rules, params, mentions = vectors.LAWS[name]
    rng = vectors.Rng(vectors.seed_for(0, f"draws.{name}", index))
    worlds, calls = [GIVEN[name]], []
    close = vectors.Close(rng, rules) if vectors.is_close(index) else None
    for _ in range(steps):
        rule, args = vectors.drawn_call(rng, mentions, close.rules if close else rules, worlds[-1], close)
        world, reply = call(rule, worlds[-1], args)
        calls.append((rule, args, reply))
        worlds.append(world)
    lines = [f"{vectors.show_fields(f'draws.{r}', vectors.RULES[r], a)} -> {reply}" for r, a, reply in calls]
    lines += vectors.world_lines(worlds[-1])
    for _ in range(vectors.SETS if params else 1):
        values = vectors.parameters(rng, mentions, name, worlds, calls)
        lines += [f"{n} = {t.show(v)}" for (n, t), v in zip(params, values)]
    return lines


vectors.law_lines = law_lines

if __name__ == "__main__":
    if sys.argv[1:] == ["digests"]:
        # A test without a parameter and without a `->` step saw the world it leaves.
        seen = vectors.world_lines(GIVEN["who_sits_stays"])
        print(f"draws.two_are_held\t{vectors.fnv(''.join(l + chr(10) for l in seen).encode()):016x}")
    vectors.main()
