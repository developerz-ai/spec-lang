"""Runs the checks of a program on `model.py`: what each step gives, and the digest of each check
(`scripts/corpus/README.md`, "The digest")."""
from model import Fail, Rng, Stop, World, choice, duration, fnv, seed_for

PREFIX, STEPS, SETTLED = 10, 40, 100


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
    return "flow" in prog or '"put"' in str(prog).replace("'", '"')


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
                w = self.run(g[1])[1].child()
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
    """The lines of trace 0, which starts where calls have led."""
    path = f"{prog['name']}.{law['name']}"
    rng = Rng(seed_for(seed, path, 0))
    w = World(prog, seed_for(seed, f"{path}#world", 0))
    w.whole = False
    timed = {d["name"] for d in prog["decls"] if any(t[0] != "event" for t in d.get("on", []))}
    not_first = timed | listeners(prog, [d["name"] for d in prog["decls"]])
    rules = [d["name"] for d in prog["decls"] if d["kind"] == "rule" and d["name"] not in not_first]
    not_called = timed | listeners(prog, caused(prog, [name for name in law["trace"] if name != "crash"]))
    calls = [name for name in law["trace"] if name not in not_called]
    led = rng.below(PREFIX + 1)
    for _ in range(led if rules else 0):
        call(w, draw_call(rng, prog, rules))
        for _ in range(SETTLED):
            ready = w.ready()
            if not ready:
                break
            w.perform(ready[rng.one_of(len(ready))], rng.one_of)
    w.queue, w.again, w.steps = [], [], []
    w.runs = {t: {k: r for k, r in by_key.items() if r.ended} for t, by_key in w.runs.items()}
    w.fires = {name for name in law["trace"] if name in timed}
    w.answers = lambda: answer(rng, "crash" in law["trace"])
    calls = [name for name in calls if name != "crash"]
    for _ in range(STEPS):
        view = {
            "call": len(calls),
            "ready": len(w.ready()),
            "advance": int(law.get("timed", False)),
            "again": len(w.again),
            "crash": int("crash" in law["trace"]),
        }
        next_ = choice(rng, view)
        if next_ is None:
            break
        kind, n = next_
        if kind == "call":
            call(w, draw_call(rng, prog, calls))
        elif kind == "ready":
            w.perform(w.ready()[n], rng.one_of)
        elif kind == "again":
            w.deliver(w.again.pop(n))
        elif kind == "crash":
            w.steps.append(("crash", [], ("ok", None)))
        else:
            due = w.due()
            if due and rng.below(2) == 0:
                w.first_due(due, rng.one_of)
            else:
                w.advance(max(1, duration(rng, law["durations"])), rng.one_of)
    steps = [f"{show_call(prog, name, args)} -> {show_reply(end)}" for name, args, end in w.steps]
    return steps + world_lines(prog, w)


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


def draw_call(rng, prog, names):
    name = names[rng.below(len(names))]
    params = next(d for d in prog["decls"] if d["name"] == name)["params"]
    return name, [draw_arg(rng, *p[1]) for p in params]


def draw_arg(rng, lo, hi):
    if rng.chance(1, 5):
        return lo if rng.chance(1, 2) else hi
    return rng.between(lo, hi)


def call(w, named):
    name, args = named
    try:
        w.begin(name, args) if w.decls[name]["kind"] == "task" else w.outcome(name, args)
    except Fail:
        pass

