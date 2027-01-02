"""Runs the checks of a program on `model.py`: what each step gives, and the digest of each check
(`scripts/corpus/README.md`, "The digest")."""
import copy

from model import Draw, Fail, Rng, Stop, World, choice, duration, fnv, seed_for

PREFIX, STEPS, SETTLED = 10, 40, 100
# A trace that has so many steps gets no further choice.
LONG = 2_000
SCENES, SPOILT, FOLLOWED = 4, 8, 200
# How many identities one choice of a law over two traces can take.
IDS = 2**20


# ---- how a value is written ----


def show(v):
    if v is None:
        return "()"
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"').replace("{", "\\{") + '"'
    if isinstance(v, list):
        return "[" + ", ".join(map(show, v)) + "]"
    raise ValueError(v)


def show_rows(rows):
    return "Map(" + ", ".join(f"{k} -> Row({v})" for k, v in sorted(rows.items())) + ")"


def show_call(prog, name, args):
    if isinstance(name, tuple):
        edge = prog["flow"][name[1]]
        return f"{prog['name']}.Life({args[0]}, to: {edge['to']})"
    if name == "crash":
        return "core.crash()"
    names = [p[0] for p in next(d for d in prog["decls"] if d["name"] == name)["params"]]
    return f"{prog['name']}.{name}(" + ", ".join(show(a) if i == 0 else f"{names[i]}: {show(a)}" for i, a in enumerate(args)) + ")"


def show_reply(end):
    return f"Ok({show(end[1])})" if end[0] == "ok" else f"Err(fail {end[1].name})"


def uses_rows(prog):
    given = [g[0] for t in prog.get("tests", []) for g in t["given"]]
    return "flow" in prog or "rows" in given or '"put"' in str(prog).replace("'", '"')


def world_lines(prog, w):
    lines = [f"{prog['name']}.log = {show(w.log)}"]
    return lines + ([f"{prog['name']}.rows = {show_rows(w.rows)}"] if uses_rows(prog) else [])


def digest(lines):
    h = 0xCBF29CE484222325
    for line in lines:
        h = fnv(line + "\n", h)
    return f"{h:016x}"


# ---- tests ----


class Tests:
    def __init__(self, prog, seed=0):
        self.prog, self.seed, self.done = prog, seed, {}
        self.tests = {t["name"]: t for t in prog.get("tests", [])}

    def run(self, name):
        """The test's lines, its end world, and its steps with what they give."""
        if name not in self.done:
            self.done[name] = self.once(self.tests[name])
        return self.done[name]

    def once(self, test):
        path = f"{self.prog['name']}.{test['name']}()"
        w = World(self.prog, seed_for(self.seed, f"{path}#world", 0))
        for i, g in enumerate(test.get("given", [])):
            if g[0] == "test":
                assert i == 0, "a test comes first"
                w = self.run(g[1])[1]
                if w is None:
                    # Nothing starts where a test stopped. `wild.py` leaves such a program out.
                    raise Stop("E-RUNTIME")
                w = w.child()
            elif g[0] == "rows":
                w.rows, w.since = dict(g[1]), dict.fromkeys(g[1], w.now)
            else:
                self.act(w, g, None)
        pick = Rng(seed_for(self.seed, f"{path}#order", 0)).one_of
        lines, said = [], []
        for step in test["do"]:
            before = len(w.log)
            try:
                given = ("ok", self.act(w, step, pick))
            except Fail as f:
                given = ("fail", f)
            except Stop as stop:
                return None, None, said + [(step, ("stop", str(stop)), [])]
            has_reply = step[0] in ("call", "start", "dead", "sent")
            if has_reply:
                lines.append(show(given[1]) if given[0] == "ok" else f"fail {given[1].name}")
            new = w.log[before:]
            lines.append(show(new) if new else str(len(w.log)))
            said.append((step, given if has_reply else None, new))
        if uses_rows(self.prog):
            lines.append(show_rows(w.rows))
        return lines + world_lines(self.prog, w), w, said

    def act(self, w, step, pick):
        what, args = step[0], step[1:]
        if what == "call":
            d = w.decls[args[0]]
            try:
                return w.direct(args[0], args[1], pick) if d["kind"] == "task" else w.outcome(args[0], args[1])
            finally:
                w.settle(pick)
        if what == "start":
            try:
                w.commit(lambda: w.start(args[0], args[1]))
            finally:
                w.settle(pick)
        elif what == "advance":
            w.advance(args[0], pick)
        elif what == "drain":
            w.drain(pick)
        elif what == "at":
            w.at(args[0])
        elif what == "seed":
            w.words = args[0] % 2**64
        elif what == "conflict":
            w.conflicts += args[0]
        elif what == "drop":
            name = f"drop_{args[1]}"
            setattr(w, name, getattr(w, name) + args[0])
        elif what == "duplicate":
            w.twice += args[0]
        elif what == "sent":
            return list(w.sent)
        elif what == "dead":
            return [f"{self.prog['name']}.{task} {key} {attempt} {error} {at}" for task, key, attempt, error, at in w.dead]
        elif what != "crash":
            raise ValueError(step)


# ---- laws ----


def trace_zero(prog, law, seed=0):
    """The lines of trace 0, which starts where calls have led. Of a law over two traces, those of the pair."""
    path = f"{prog['name']}.{law['name']}"
    rng = Rng(seed_for(seed, path, 0))
    w = World(prog, seed_for(seed, f"{path}#world", 0))
    w.whole = False
    of = Choices(prog, law)
    lead(prog, law, rng, w, of.ints)
    begins(prog, law, w)
    if law.get("beside"):
        return pair(prog, of, rng, w)
    for _ in range(STEPS):
        what = of.next(rng, w) if len(w.steps) < LONG else None
        if what is None:
            break
        of.happens(w, what, rng)
    return trace_lines(prog, w)


class Choices:
    """What the traces of a law are made of."""

    def __init__(self, prog, law):
        self.calls, self.ints, self.near = called(prog, law), mentioned(prog, law), lengths(prog)
        self.passes, self.crash = timed(prog, law), "crash" in law["trace"]

    def next(self, rng, w):
        """What happens next in `w`: `("call", name, args)`, `("ready" | "again" | "due", which)`, `("advance", d)`,
        `("crash", None)`, or None."""
        view = {
            "call": len(self.calls),
            "ready": len(w.ready()),
            "advance": int(self.passes),
            "again": len(w.again),
            "crash": int(self.crash),
        }
        what = choice(rng, view)
        if what is None or what[0] in ("ready", "again"):
            return what
        if what[0] == "call":
            return ("call", *draw_call(rng, w, self.calls, self.ints))
        if what[0] == "crash":
            return "crash", None
        due = tied(w)
        if due and rng.below(2) == 0:
            return "due", rng.one_of(len(due))
        return "advance", max(1, duration(rng, self.near))

    def happens(self, w, what, rng):
        """From `rng` comes which of several is first meanwhile, and what the outside answers. False: there is no such
        thing in `w`."""
        w.answers = lambda _: answer(rng, self.crash)
        kind, n = what[:2]
        there = {"ready": w.ready, "again": lambda: w.again, "due": lambda: tied(w)}.get(kind)
        if there and n >= len(there()):
            return False
        if kind == "call":
            call(w, what[1:])
        elif kind == "ready":
            w.perform(w.ready()[n], rng.one_of)
        elif kind == "again":
            w.deliver(w.again.pop(n))
        elif kind == "due":
            w.first_due(w.due(), lambda _: n)
        elif kind == "advance":
            w.advance(n, rng.one_of)
        else:
            w.steps.append(("crash", [], ("ok", None)))
        return True


def tied(w):
    """All that is due at the least time."""
    due = w.due()
    return [d for d in due if d[0] == due[0][0]]


# ---- two traces ----


def pair(prog, of, rng, first):
    """The lines of a run from `first`, and of the run beside it."""
    second, begin, numbers = copy.deepcopy(first), first.ids // IDS + 1, {}

    def makes(w, made, what, order, rng):
        name = show_call(prog, *what[1:]) if what[0] == "call" else str(order)
        made[name] = made.get(name, 0) + 1
        one = (name, made[name] - 1)
        w.words = seed_for(w.seed, *one) if what[0] == "call" else order
        w.ids = (begin + numbers.setdefault(one, len(numbers))) * IDS
        return of.happens(w, what, rng)

    choices, made = [], {}
    for _ in range(STEPS):
        what = of.next(rng, first) if len(first.steps) < LONG else None
        if what is None:
            break
        order = rng.state
        if makes(first, made, what, order, rng):
            choices.append((what, order))

    n, made = len(choices), {}
    own, then = [0] * (n + 1), ["same"] * n
    for _ in range(rng.below(4) + 1):
        at, how = rng.below(n + 1), rng.below(4)
        if at == n or how == 3:
            own[at] += 1
        elif how < 2:
            then[at] = "without"
        elif then[at] == "same":
            then[at] = "changed"
    for at in range(n + 1):
        for _ in range(own[at]):
            what = of.next(rng, second)
            if what is not None:
                order = rng.word()
                makes(second, made, what, order, Rng(order))
        if at == n or then[at] == "without":
            continue
        what, order = choices[at]
        if then[at] == "changed":
            if what[0] != "call" or not what[2]:
                continue
            _, others = draw_call(rng, second, [what[1]], of.ints)
            which = rng.below(len(others))
            what = ("call", what[1], [others[i] if i == which else a for i, a in enumerate(what[2])])
        makes(second, made, what, order, Rng(order))
    return trace_lines(prog, first) + trace_lines(prog, second)


def lead(prog, law, rng, w, ints):
    """The calls that lead to where a trace starts."""
    rules, led = starts(prog, law), rng.below(PREFIX + 1)
    for _ in range(led if rules else 0):
        call(w, draw_call(rng, w, rules, ints))
        for _ in range(SETTLED):
            ready = w.ready()
            if not ready:
                break
            w.perform(ready[rng.one_of(len(ready))], rng.one_of)


def begins(prog, law, w):
    """From here on a step is one of the trace, and nothing is under way."""
    w.queue, w.again, w.steps = [], [], []
    w.runs = {t: {k: r for k, r in by_key.items() if r.ended} for t, by_key in w.runs.items()}
    w.fires = {name for name in law["trace"] if name in timers(prog)}


def called(prog, law):
    """What a trace of the law calls itself."""
    not_called = timers(prog) | listeners(prog, caused(prog, set(law["trace"]) - {"crash"})) | {"crash"}
    return [name for name in law["trace"] if name not in not_called]


def trace_lines(prog, w):
    steps = [f"{show_call(prog, name, args)} -> {show_reply(end)}" for name, args, end in w.steps]
    return steps + world_lines(prog, w)


# ---- planned faults ----


def calls_out(prog, law):
    """Of what the law names, that which leads to a task that calls the outside."""
    outside = {d["name"] for d in prog["decls"] if d["kind"] == "task" and {"send", "ask", "sure"} & {*map(str, atoms(d["body"]))}}
    return [name for name in law["trace"] if name != "crash" and caused(prog, {name}) & outside]


def planned(prog, law, seed=0):
    """The lines of every trace of a law whose faults are planned, one trace after the other."""
    lines = []
    for scene in range(SCENES if calls_out(prog, law) else 0):
        number = seed_for(seed, f"{prog['name']}.{law['name']}#fault", scene)
        _, made = follow(prog, law, scene, number)
        plans = []
        for n, loses in enumerate(made[:SPOILT]):
            if loses:
                plans += [("lose reply", n, False), ("lose request", n, False), ("lose reply", n, True)]
            if "crash" in law["trace"]:
                plans.append(("crash", n, False))
        for plan in plans:
            lines += follow(prog, law, scene, number, plan)[0]
        if made:
            lines += follow(prog, law, scene, number, twice=True)[0]
    return lines


def follow(prog, law, scene, number, plan=("reply", 0, False), twice=False):
    """The lines of one scene, and of each call to the outside whether it can be lost."""
    rng, w, made = Rng(number), World(prog, number), []
    w.whole = False
    ints = mentioned(prog, law)
    if scene > 0:
        lead(prog, law, rng, w, ints)
    begins(prog, law, w)
    how, at, on = plan

    def answers(loses):
        made.append(loses)
        n = len(made) - 1
        return how if n == at or on and n > at else "reply"

    w.answers = answers
    names = [name for name in called(prog, law) if name in calls_out(prog, law)]
    first = draw_call(rng, w, names, ints) if names else None
    if first:
        call(w, first)
    elif w.due():
        w.first_due(w.due(), lambda _: 0)
    ends(w, rng)
    if twice and first and w.decls[first[0]]["kind"] == "task":
        call(w, first)
        ends(w, rng)
    elif twice and w.again:
        w.deliver(w.again.pop())
        ends(w, rng)
    return trace_lines(prog, w), made


def ends(w, rng):
    """What is ready runs, the first first, and what sleeps goes on at its time, until no run is left."""
    for _ in range(FOLLOWED):
        ready = w.ready()
        if ready:
            w.perform(ready[0], rng.one_of)
        elif any(r.wakes is not None and not r.ended for by_key in w.runs.values() for r in by_key.values()):
            w.first_due(w.due(), lambda _: 0)
        else:
            return


def timers(prog):
    """The rules and tasks that time calls."""
    return {d["name"] for d in prog["decls"] if any(t[0] != "event" for t in d.get("on", []))}


def reads_clock(d):
    return any(x == "now" or isinstance(x, str) and "{now}" in x for x in atoms(d))


def atoms(x):
    if isinstance(x, dict):
        x = [v for k, v in x.items() if k not in ("name", "kind")]
    if isinstance(x, (list, tuple)):
        for y in x:
            yield from atoms(y)
    else:
        yield x


def timed(prog, law):
    """Whether time makes a difference in a law: it traces a timer, or what it causes reads the clock, moves a record
    that has a deadline, or runs."""
    reached = [d for d in prog["decls"] if d["name"] in caused(prog, set(law["trace"]) - {"crash"})]
    deadline = any("after" in e for e in prog.get("flow", []))
    writes = any(op in ("put", "move", "drop") for d in reached for op in atoms(d["body"]))
    return bool(
        timers(prog) & set(law["trace"])
        or any(reads_clock(d) or d["kind"] == "task" for d in reached)
        or deadline and writes
    )


def lengths(prog):
    """0 and every length of time that a declaration names, which for one that reads the clock is the 1 ns it divides
    by."""
    found = {0}
    for d in prog["decls"]:
        found |= {1} if reads_clock(d) else set()
        found |= {t[1] for t in d.get("on", []) if t[0] == "every"}
        found |= {r["backoff"] for r in d.get("retry", []) if isinstance(r.get("backoff"), int)}
        found |= {d["within"][0]} if "within" in d else set()
        found |= {limit for limit in timeouts(d["body"]) if limit is not None}
    return sorted(found | {e["after"] for e in prog.get("flow", []) if "after" in e})


def timeouts(x):
    if isinstance(x, (list, tuple)):
        if len(x) == 3 and x[0] == "race":
            yield x[2]
        for y in x:
            yield from timeouts(y)


def said(prog, name, what):
    """The names that `what` stands before in the body of a declaration: `["emit", name, ..]`, at any depth."""
    def walk(x):
        if isinstance(x, (list, tuple)):
            if len(x) > 1 and x[0] in what and isinstance(x[1], str):
                yield x[1]
            for y in x:
                yield from walk(y)

    d = next(d for d in prog["decls"] if d["name"] == name)
    return set(walk(d["body"]))


def listeners(prog, names):
    """Who hears an event that one of these rules emits."""
    events = set().union(*(said(prog, n, ["emit"]) for n in names))
    return {d["name"] for d in prog["decls"] for t in d.get("on", []) if t[0] == "event" and t[1] in events}


def caused(prog, names):
    """These and all they lead to."""
    found, new = set(), set(names)
    while new - found:
        found |= new
        new = listeners(prog, found) | set().union(*(said(prog, n, ["call", "start"]) for n in found))
        clauses = [c for d in prog["decls"] if d["name"] in found for c in d.get("retry", [])]
        new |= {c["exhausted"] for c in clauses if c.get("exhausted")}
    return found


def answer(rng, crash):
    n = rng.one_of(8)
    return "reply" if n < 5 else ["lose reply", "lose request", "crash" if crash else "reply"][n - 5]


def starts(prog, law):
    """The rules whose calls lead to the start of a trace. Not a timer's, not one that hears an event of the program, and
    one that only rules and tasks call only where the law traces it."""
    others = timers(prog) | listeners(prog, [d["name"] for d in prog["decls"]]) | inner(prog) - set(law["trace"])
    return [d["name"] for d in prog["decls"] if d["kind"] == "rule" and d["name"] not in others]


def inner(prog):
    """The rules that are not `pub`, have no trigger, and that another rule or task calls, or names in `exhausted:`."""
    called = set()
    for d in prog["decls"]:
        left = {c["exhausted"] for c in d.get("retry", []) if c.get("exhausted")}
        called |= (said(prog, d["name"], ["call"]) | left) - {d["name"]}
    return {d["name"] for d in prog["decls"] if d["name"] in called and not d.get("pub") and not d.get("on")}


def mentioned(prog, law):
    """The whole numbers written in a law, a 1 when it counts, and in all it reaches: its start rules, what its trace
    causes, what these call. Not a length of time, and not how often a task tries again."""
    decls = {d["name"]: d for d in prog["decls"]}
    todo = caused(prog, set(law["trace"]) - {"crash"}) | set(starts(prog, law))
    reached, found = set(), {1} if law["says"] == "counts" else set()
    while todo:
        d = decls[todo.pop()]
        reached.add(d["name"])
        todo |= (said(prog, d["name"], ["call", "start"]) | {c["exhausted"] for c in d.get("retry", []) if c.get("exhausted")}) - reached
        for name, ends, *default in d["params"]:
            found |= {*ends, *numbers(default)}
        found |= {n for part in ("body", "access", "guards", "key") for n in numbers(d.get(part))}
        # `next_tick` of core, which the note calls.
        found |= {n for t in d.get("on", []) if t[0] == "tick" for n in (t[1], 1000, 10**9)}
    # `-5` is written with a 5.
    return sorted(found | {-n for n in found if n < 0})


def numbers(x):
    """The numbers of an expression or of statements; the limit of a `race` is a length of time."""
    if isinstance(x, (list, tuple)):
        for y in x[:2] if len(x) == 3 and x[0] == "race" else x:
            yield from numbers(y)
    elif isinstance(x, int) and not isinstance(x, bool):
        yield x


def draw_call(rng, w, names, ints):
    name = names[rng.below(len(names))]
    draw = Draw(rng, ints, [key for key in sorted(w.rows)])
    return name, [draw.of(*p[1]) for p in w.decls[name]["params"]]


def call(w, named):
    name, args = named
    try:
        w.begin(name, args) if w.decls[name]["kind"] == "task" else w.outcome(name, args)
    except Fail:
        pass

