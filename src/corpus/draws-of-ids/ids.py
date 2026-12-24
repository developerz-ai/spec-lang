#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation" and
"Chance") by the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or
a printer.

    python3 ids.py digests > digests.tsv     the digest of every check at the default settings
    python3 ids.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import List, Map, Mentions, Record, Set, Type


class Id(Type):
    """Of one kind: those of another stand at another type."""

    repeats = True

    def fresh(self, d):
        return d.rng.between(1, 9)

    def show(self, v):
        return f"Id({v})"


USER, ROOM = Id(), Id()
OF_ROOM = Record("Room", ("owner", USER), ("guests", Set(USER)))
ANA = 7700

vectors.MODULE = "draws"
vectors.STATES = [("rooms", Map(ROOM, OF_ROOM), ())]
vectors.INITIAL = ((),)
vectors.RULES = {
    "open": [("by", USER)],
    "enter": [("by", USER), ("id", ROOM)],
    "close": [("by", USER), ("id", ROOM)],
}
# Of the trace that is worked out: the seed of its world, and how many ids it has made.
world = {"seed": 0, "ids": 0}


def made():
    n = world["ids"]
    world["ids"] += 1
    return (1 << 32) + (((n ^ world["seed"] % (1 << 32)) * 0x9E3779B1) % (1 << 32))


def call(rule, w, a):
    rooms = dict(w[0])
    if rule == "open":
        room = made()
        rooms[room] = (a[0], ())
        return (tuple(sorted(rooms.items())),), f"Ok(Id({room}))"
    if a[1] not in rooms:
        return w, "Err(fail NoRoom)"
    owner, guests = rooms[a[1]]
    if rule == "enter":
        rooms[a[1]] = (owner, tuple(sorted({*guests, a[0]})))
    elif owner != a[0]:
        return w, "Err(fail NotYours)"
    else:
        del rooms[a[1]]
    return (tuple(sorted(rooms.items())),), "Ok(())"


vectors.call = call
vectors.UNDER = []
vectors.PROPERTIES = {
    "of_two_kinds": ([("a", USER), ("b", USER), ("c", ROOM), ("us", List(USER)), ("d", ROOM)], Mentions(())),
    "of_a_constant": ([("a", USER), ("r", ROOM), ("x", OF_ROOM)], Mentions({7700}, consts=[(USER, ANA)])),
}
vectors.LAWS = {
    "only_the_owner_closes": (["open", "enter", "close"], [("i", ROOM)], Mentions(())),
    "a_guest_stays": (["enter"], [("who", USER), ("i", ROOM)], Mentions(())),
    "somebody_owns_it": (["open", "close"], [], Mentions({7700}, consts=[(USER, ANA)])),
}
of_any_program = vectors.law_lines


def law_lines(name, index, steps, prefix):
    world.update(seed=vectors.seed_for(0, f"draws.{name}#world", index), ids=0)
    return of_any_program(name, index, steps, prefix)


vectors.law_lines = law_lines

if __name__ == "__main__":
    vectors.main()
