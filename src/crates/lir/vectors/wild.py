#!/usr/bin/env python3
"""Programs that nobody thought of: drawn ones of the form of `programs.py`, each written as `write.py` writes its own.

    python3 wild.py <dir> <from> <to> [seeds] [ahead]

`<dir>` must be new. Program `g<n>` is the same in every run. `<dir>/digests.tsv` has `seed TAB check TAB digest` for
each seed below `seeds` (1 when left out). With `ahead` it has what not every printer prints: its tasks call any task, also
one that has a run of its own, and two of its laws are over two traces. A program that stops, or that the model needs more than a few seconds for, is left out.
"""
import json
import pathlib
import random
import signal
import sys

from model import SECOND, Stop, promises
from runs import Tests, atoms, digest, trace_zero, uses_rows
from write import Source, as_json

ANY = (0, 10**18)
ERRORS = ["No", "Late", "Early"]
PATIENCE = 3


class Slow(Exception):
    pass


class Wild:
    """One program. A declaration calls only those before it, and emits only events that nobody before it hears, so no
    program goes round for ever."""

    def __init__(self, n, ahead=False):
        self.r = r = random.Random(n)
        self.ahead = ahead
        self.decls, self.names = [], 0
        self.flow = r.random() < 0.45
        self.rows = self.flow or r.random() < 0.3
        self.wire = r.random() < 0.35
        self.events = {f"e{k}": r.sample(["n", "k", "m"], r.randint(1, 3)) for k in range(r.randint(0, 2))}
        self.heard = {e: -1 for e in self.events}
        self.name = f"g{n}"

    # -- expressions --

    def value(self, names, inside=False):
        c = self.r.random()
        if names and c < 0.5:
            return self.r.choice(names)
        if c < 0.8:
            return self.r.randint(0, 9)
        return ["seen"] if inside else ["add", self.value(names, True), self.value(names, True)]

    def values(self, params, names):
        return [self.value(names) for _ in params]

    def cond(self, names, task=False):
        c = self.r.random()
        if self.rows and c < 0.2:
            return ["is", self.value(names), self.r.choice("ABC")]
        if self.rows and c < 0.35:
            return ["has", self.value(names)]
        if c < 0.45:
            return ["not", self.cond(names, task)]
        if c < 0.6:
            return ["eq", self.value(names), self.value(names)]
        # In the body of a task a read of the clock is a step, which `model.py` has as a statement only.
        if c < 0.68 and not task:
            return ["lt", ["now"], self.r.randint(0, 30) * SECOND]
        return ["lt", self.value(names), self.value(names)]

    def fresh(self):
        self.names += 1
        return f"x{self.names}"

    # -- calls --

    def earlier(self, kind):
        return [d for d in self.decls if d["kind"] == kind]

    def gives(self, call):
        """Whether it has a value."""
        if call[0] == "call":
            return any(op[0] == "return" for d in self.decls if d["name"] == call[1] for op in d["body"])
        return call[0] in ("ask", "sure")

    def call(self, kind, names, how="call"):
        d = self.r.choice(self.earlier(kind))
        return [how, d["name"], self.values(d["params"], names)]

    def from_task(self, names):
        c = self.r.random()
        plain = [d for d in self.earlier("task") if self.ahead or not promises(d)]
        if self.wire and c < 0.35:
            return [self.r.choice(["ask", "ask", "send", "sure"]), self.value(names)]
        if plain and c < 0.5:
            d = self.r.choice(plain)
            return ["call", d["name"], self.values(d["params"], names)]
        return self.call("rule", names)

    def kept(self, call, names):
        """The statement of a call, which keeps its value when it has one."""
        if not self.gives(call):
            return ["do", call]
        names.append(self.fresh())
        return ["let", names[-1], call if self.r.random() < 0.6 else ["else", call, self.r.randint(0, 9)]]

    # -- bodies --

    def branch(self, body, names, depth, task):
        return ["if", self.cond(names, task), body(names, depth + 1), self.r.choice([[], body(names, depth + 1)])]

    def rule(self, names, depth=0):
        r, out, names = self.r, [], list(names)
        free = [e for e in self.events if self.heard[e] < len(self.decls)]
        for _ in range(r.randint(1, 3 if depth else 4)):
            c = r.random()
            if c < 0.35:
                some = [f"{{{x}}}" for x in r.sample(names, min(len(names), 2))]
                out.append(["log", " ".join([f"r{len(self.decls)}", *some, *r.choice([[], ["{now}"], ["{seen}"]])])])
            elif c < 0.45 and depth < 2:
                out.append(self.branch(self.rule, names, depth, False))
            elif c < 0.55 and self.earlier("rule"):
                out.append(self.kept(self.call("rule", names), names))
            elif c < 0.65 and self.earlier("task"):
                out.append(["do", self.call("task", names, "start")])
            elif c < 0.75 and free:
                e = r.choice(free)
                out.append(["emit", e, self.values(self.events[e], names)])
            elif c < 0.88 and self.rows:
                key = self.value(names)
                out.append(r.choice([["put", key, r.choice("ABC")], ["move", key, r.choice("ABC")], ["drop", key]]))
            elif c < 0.92:
                x = self.fresh()
                out += [["let", x, r.choice([["id"], ["int", 0, r.randint(0, 9)], ["token"]])], ["log", f"{{{x}}}"]]
            elif c < 0.96:
                return out + [["fail", r.choice(ERRORS)]]
        return out or [["log", "nothing"]]

    def task(self, names, depth=0):
        r, out, names = self.r, [], list(names)
        for _ in range(r.randint(1, 4)):
            c = r.random()
            if c < 0.4:
                out.append(self.kept(self.from_task(names), names))
            elif c < 0.56:
                names.append(self.fresh())
                out.append(["look", names[-1]] if c < 0.5 else ["let", names[-1], ["now"]])
            elif c < 0.66 and depth < 2:
                out.append(self.branch(self.task, names, depth, True))
            elif c < 0.8:
                calls = [self.from_task(names) for _ in range(r.randint(2, 3))]
                found = [self.fresh() for _ in calls]
                out.append(["all", found, calls])
                names += [x for x, call in zip(found, calls) if self.gives(call)]
            elif c < 0.9:
                calls = [call for call in (self.from_task(names) for _ in range(3)) if self.gives(call)]
                if calls:
                    race = ["race", calls, r.choice([None, 0, 5 * SECOND])]
                    names.append(self.fresh())
                    out.append(["let", names[-1], race if r.random() < 0.5 else ["else", race, r.randint(0, 9)]])
            elif c < 0.95 and self.earlier("task"):
                out.append(["do", self.call("task", names, "start")])
            else:
                return out + [["fail", r.choice(ERRORS)]]
        return out or [["look", self.fresh()]]

    # -- declarations --

    def decl(self, n):
        r = self.r
        kind = "task" if n > 1 and r.random() < 0.45 else "rule"
        names = r.sample(["n", "k", "m"], r.randint(0, 2))
        on = []
        hears = [e for e, params in self.events.items() if set(names) <= set(params)]
        if hears and r.random() < 0.35:
            on.append(["event", r.choice(hears)])
            self.heard[on[0][1]] = n
        elif not names and r.random() < 0.4:
            on.append(r.choice([["every", r.randint(1, 12) * SECOND], ["tick", r.choice([1, 2, 3])]]))
        d = {"kind": kind, "name": f"d{n}", "params": [[p, list(ANY)] for p in names]}
        d["body"] = self.rule(names) if kind == "rule" else self.task(names)
        if kind == "rule" and r.random() < 0.3:
            d["pub"] = True
        if on:
            d["on"] = on
        elif d["body"][-1][0] != "fail" and r.random() < 0.4:
            d["body"].append(["return", self.value(names)])
        if r.random() < 0.2:
            d["access"] = [[self.cond(names), r.choice([None, "Closed"])]]
        if r.random() < 0.2:
            d["guards"] = [[self.cond(names), "Full"]]
        if names and r.random() < 0.3:
            d["key"] = r.choice([*names, ["add", names[0], 1]])
        if kind == "task" and r.random() < 0.5:
            may = self.fails(d)
            d["retry"] = [self.clause(names, may) for _ in range(r.choice([1, 1, 2]))]
        if kind == "task" and r.random() < 0.2:
            # A task that is stopped ends well without a result, so it may not have one.
            over = ["refuse"] if d["body"][-1][0] == "return" else ["stop", "refuse"]
            d["within"] = [r.choice([0, SECOND, 3 * SECOND]), r.choice(over)]
        return d

    def fails(self, d):
        """The errors that a program names on the way through `d`: a clause for another one is a mistake."""
        found, todo, seen = set(), [d], set()
        while todo:
            x = todo.pop()
            words = list(atoms([x["body"], x.get("access", []), x.get("guards", [])]))
            found |= {w for w in words if w in (*ERRORS, "Closed", "Full")}
            found |= {"Unreachable"} if {"ask", "send"} & set(map(str, words)) else set()
            calls = [c for c in self.decls if c["name"] in words and c["name"] not in seen]
            seen |= {c["name"] for c in calls}
            todo += calls
        return sorted(found)

    def clause(self, names, may):
        r, clause = self.r, {"tries": self.r.randint(1, 4)}
        takes = [d["name"] for d in self.earlier("rule") if {p[0] for p in d["params"]} <= set(names)]
        if may and r.random() < 0.5:
            clause["on"] = r.choice(may)
        if r.random() < 0.6:
            clause["backoff"] = r.choice([SECOND, 2 * SECOND, 4 * SECOND, "exponential"])
        if takes and r.random() < 0.4:
            clause["exhausted"] = r.choice(takes)
        return clause

    # -- checks --

    def step(self):
        r, c = self.r, self.r.random()
        kind = "task" if self.earlier("task") and c < 0.15 else "rule"
        d = r.choice(self.earlier("task") if kind == "task" else self.decls)
        if c < 0.6:
            return ["start" if kind == "task" else "call", d["name"], [r.randint(0, 4) for _ in d["params"]]]
        return r.choice([
            *[["advance", n * SECOND] for n in (0, 1, 2, 5, 12)],
            ["drain"], ["dead"], ["dead"], ["at", r.randint(0, 20) * SECOND], ["conflict", r.randint(1, 6)],
            ["drop", r.randint(1, 2), r.choice(["reply", "request"])], ["duplicate", 1], ["seed", r.randint(0, 99)],
        ])

    def test(self, n):
        r, given = self.r, []
        if n and r.random() < 0.3:
            given = [("test", f"t{n - 1}")]
        elif self.rows and r.random() < 0.4:
            rows = {k: r.choice("ABC") for k in range(r.randint(1, 3))}
            given = [("at", r.randint(0, 9) * SECOND), ("rows", rows)]
        return {"name": f"t{n}", "given": given, "do": [self.step() for _ in range(r.randint(2, 7))]}

    def law(self, n):
        trace = self.r.sample([d["name"] for d in self.decls], self.r.randint(1, 4))
        return {"name": f"w{n}", "trace": trace + (["crash"] if self.r.random() < 0.3 else []), "says": "counts"}

    def edge(self):
        r, ends = self.r, {"from": self.r.choice("ABC"), "to": self.r.choice("ABC")}
        if r.random() < 0.2:
            return {**ends, "after": r.choice([2, 4, 7]) * SECOND}
        return {**ends, "via": r.choice(self.earlier("rule"))["name"]}

    def program(self):
        for n in range(self.r.randint(5, 10)):
            self.decls.append(self.decl(n))
        prog = {"name": self.name, "about": "Drawn by `wild.py`.", "decls": self.decls}
        if self.events:
            prog["events"] = self.events
        if self.flow:
            prog["flow"] = [self.edge() for _ in range(self.r.randint(3, 11))]
            # A write of a status that no edge leads to by its rule is refused before anything runs.
            for via, to in moves(self.decls):
                if not any(e.get("via") == via and e["to"] == to for e in prog["flow"]):
                    prog["flow"].append({"from": self.r.choice("ABC"), "to": to, "via": via})
        prog["tests"] = [self.test(n) for n in range(4)]
        prog["laws"] = [self.law(n) for n in range(5)]
        if self.ahead:
            prog["laws"] += [{**law, "name": f"two_{law['name']}", "beside": True} for law in prog["laws"][:2]]
        return prog


def moves(decls):
    """Each rule with each status that it writes."""
    def of(x):
        if isinstance(x, list):
            if len(x) == 3 and x[0] == "move":
                yield x[2]
            for y in x:
                yield from of(y)
    return [(d["name"], to) for d in decls for to in sorted(set(of(d["body"])))]


def ends(prog, seed):
    """Each check with its digest."""
    checks = Tests(prog, seed)
    for t in prog["tests"]:
        lines, _, said = checks.run(t["name"])
        yield t["name"], digest(lines) if lines is not None else f"fail {said[-1][1][1]}"
    for law in prog["laws"]:
        yield law["name"], digest(trace_zero(prog, law, seed))


def slow(*_):
    raise Slow


def main(to, first, last, seeds=1, ahead=None):
    to = pathlib.Path(to)
    to.mkdir()
    signal.signal(signal.SIGALRM, slow)
    lines, left_out = [], 0
    for n in range(int(first), int(last)):
        prog = Wild(n, ahead == "ahead").program()
        # Something reads `rows`, and nothing declares them.
        if not uses_rows(prog) and any(f'"{op}"' in json.dumps(prog["decls"]) for op in ("is", "has", "move", "drop")):
            left_out += 1
            continue
        # Again each second: what a test does last (`finally`) may take long too.
        signal.setitimer(signal.ITIMER_REAL, PATIENCE, 1)
        try:
            found = [f"{seed}\t{prog['name']}.{name}\t{end}" for seed in range(int(seeds)) for name, end in ends(prog, seed)]
            checks = Tests(prog)
            source, data = Source(prog).write(checks), as_json(prog, checks)
        except (Slow, Stop):
            left_out += 1
            continue
        finally:
            signal.setitimer(signal.ITIMER_REAL, 0)
        lines += found
        (to / f"{prog['name']}.slg").write_text(source)
        (to / f"{prog['name']}.json").write_text(data)
    (to / "digests.tsv").write_text("".join(f"{line}\n" for line in lines))
    print(f"{len(lines)} checks; {left_out} programs left out")


if __name__ == "__main__":
    main(*sys.argv[1:])
