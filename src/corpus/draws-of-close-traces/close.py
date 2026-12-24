#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation",
"Close traces", "Traces") by the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine,
the evaluator or a printer.

    python3 close.py digests > digests.tsv     the digest of every check at the default settings
    python3 close.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Alias, Map, Mentions, Range, Set, Time, Under

NUMBER, TIME = Range(1, 30), Time()
BOOK, MEMBER = Alias(NUMBER), Alias(NUMBER)
DAY = 86_400_000_000_000
LENGTHS = [0, DAY, 2 * DAY]
# How much falls due in one advance of a trace.
FALLEN = 100

vectors.MODULE = "draws"
vectors.STATES = [
    ("out", Map(BOOK, MEMBER), ()),
    ("held", Map(BOOK, TIME), ()),
    ("members", Set(MEMBER), ()),
    ("warned", Under("pii", Set(MEMBER)), ()),
]
vectors.INITIAL = ((), (), (), ())
CALLED = {
    "join": [("m", MEMBER)],
    "borrow": [("b", BOOK), ("m", MEMBER)],
    "give_back": [("b", BOOK)],
    "warn": [("m", Under("pii", MEMBER))],
}
vectors.RULES = {**CALLED, "lapse": []}


def call(rule, w, a, now):
    out, held, members, warned = dict(w[0]), dict(w[1]), set(w[2]), set(w[3])
    if rule == "join":
        if a[0] in members:
            return w, "Err(fail Known)"
        members.add(a[0])
    elif rule == "borrow":
        if a[1] not in members:
            return w, "Err(fail Stranger)"
        if a[0] in out:
            return w, "Err(fail IsOut)"
        held.pop(a[0], None)
        out[a[0]] = a[1]
    elif rule == "give_back":
        if a[0] not in out:
            return w, "Err(fail NotOut)"
        del out[a[0]]
        held[a[0]] = now + 2 * DAY
    elif rule == "warn":
        if a[0] in warned:
            return w, "Err(fail Known)"
        warned.add(a[0])
    else:
        held = {b: until for b, until in held.items() if until > now}
    return tuple(tuple(sorted(x)) for x in (out.items(), held.items(), members, warned)), "Ok(())"


KEEPS = [(TIME, 2 * DAY)]
OF_CALLS = Mentions({1, 30}, times={2 * DAY}, consts=KEEPS)
# What the note of its timer says too.
OF_LAPSE = Mentions({1, 30}, times={DAY, 2 * DAY}, consts=KEEPS)
vectors.PROPERTIES = {}
vectors.LAWS = {
    "nobody_holds_what_is_out": (["join", "borrow", "give_back"], [], OF_LAPSE),
    "who_gives_back_had_it": (["borrow", "give_back", "warn"], [("b", BOOK)], OF_CALLS),
    "a_member_stays": (["join"], [("m", MEMBER)], OF_CALLS),
}
TIMED = {"nobody_holds_what_is_out", "who_gives_back_had_it"}
# The laws in whose traces the timer of `lapse` fires.
FIRES = {"nobody_holds_what_is_out"}
vectors.UNDER = [("nobody_holds_what_is_out", lambda w, _: not {b for b, _ in w[0]} & {b for b, _ in w[1]})]


class Trace:
    def __init__(self, name, rng, world):
        self.rng, self.world, self.now, self.due = rng, world, 0, DAY
        self.is_timed, self.fires = name in TIMED, name in FIRES
        self.calls, self.worlds = [], [world]

    def step(self, rule, args):
        self.world, reply = call(rule, self.world, args, self.now)
        self.calls.append((rule, args, reply))
        self.worlds.append(self.world)

    def falls_due(self):
        """The timer, by itself: no step where it changes nothing."""
        self.now, self.due = max(self.now, self.due), self.due + DAY
        if call("lapse", self.world, [], self.now)[0] != self.world:
            self.step("lapse", [])

    def advance(self, by):
        target = self.now + by
        for _ in range(FALLEN):
            if not self.fires or self.due > target:
                self.now = target
                return
            self.falls_due()

    def moment(self):
        """Near the next moment; False where none is to come."""
        due = max(self.now, self.due) if self.fires else None
        edges = [t + d for _, t in self.world[1] for d in LENGTHS if t + d > self.now]
        edge = min(edges, default=None)
        if due is not None and (edge is None or self.rng.chance(1, 2)):
            at = due
        elif edge is not None:
            at = edge
        else:
            return False
        way = self.rng.below(4)
        if way == 0 and at == due:
            self.falls_due()
        elif way == 0:
            self.advance(at - self.now)
        elif way == 1:
            self.advance(max(at - self.now - 1, 1))
        else:
            self.advance(at - self.now + 1)
        return True

    def passes(self, close):
        if close and self.rng.chance(3, 4) and self.moment():
            return
        if self.fires and self.rng.below(2) == 0:
            self.falls_due()
            return
        way = self.rng.below(4)
        if way == 3:
            self.advance(max(self.rng.between(0, 2 * LENGTHS[-1]), 1))
        else:
            self.advance(max(self.rng.pick(LENGTHS) + (0, 1, -1)[way], 1))


def shown(rule, args):
    return vectors.show_fields(f"draws.{rule}", vectors.RULES[rule], args) if args else f"draws.{rule}()"


def law_lines(name, index, steps, prefix):
    rules, params, mentions = vectors.LAWS[name]
    rng = vectors.Rng(vectors.seed_for(0, f"draws.{name}", index))
    w = vectors.lawful(rng, mentions, name) if index % 2 else None
    if w is None:
        w = vectors.INITIAL
        for _ in range(rng.below(prefix + 1)):
            rule, args = vectors.drawn_call(rng, mentions, list(CALLED), w)
            w, _ = call(rule, w, args, 0)
    trace = Trace(name, rng, w)
    close = vectors.Close(rng, rules) if vectors.is_close(index) else None
    for _ in range(steps):
        # A call weighs 4, time 2; where only a call is possible nothing is drawn.
        if trace.is_timed and rng.below(6) >= 4:
            trace.passes(close)
        else:
            trace.step(*vectors.drawn_call(rng, mentions, close.rules if close else rules, trace.world, close))
    lines = [f"{shown(rule, args)} -> {reply}" for rule, args, reply in trace.calls]
    lines += vectors.world_lines(trace.world)
    for _ in range(vectors.SETS if params else 1):
        values = vectors.parameters(rng, mentions, name, trace.worlds, trace.calls)
        lines += [f"{n} = {t.show(v)}" for (n, t), v in zip(params, values)]
    return lines


vectors.law_lines = law_lines

if __name__ == "__main__":
    vectors.main()
