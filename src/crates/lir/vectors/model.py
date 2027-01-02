"""A small model of `../README.md`, "The world": what a program's log, replies and digests are.

It is written from that text alone and shares no code with the toolchain. It keeps the body of a run as a Python generator
that waits where it stopped, where every side of the toolchain runs the body again from its journal: the two must agree.

A program is plain data (`programs.py`); `write.py` writes it as spec-lang source and as JSON, with what this model says.
"""
import copy
import re

M64 = (1 << 64) - 1
GOLDEN = 0x9E3779B97F4A7C15
SECOND = 10**9
CONFLICTS = 5
SETTLE = 100_000
FALLEN = 100


# ---- chance ----


def mix(z):
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
    return z ^ (z >> 31)


class Rng:
    """SplitMix64."""

    def __init__(self, seed):
        self.state = seed & M64

    def word(self):
        self.state = (self.state + GOLDEN) & M64
        return mix(self.state)

    def below(self, n):
        return self.word() % n if n else 0

    def between(self, lo, hi):
        if hi <= lo:
            return lo
        high = self.word()
        return lo + ((high << 64) | self.word()) % (hi - lo + 1)

    def chance(self, num, den):
        return self.below(den) < num

    def one_of(self, n):
        return self.below(n) if n > 1 else 0


def fnv(text, h=0xCBF29CE484222325):
    for b in text.encode():
        h = ((h ^ b) * 0x100000001B3) & M64
    return h


class Draw:
    """The arguments of one call, all of them ranges: "Generation" of the README, as far as that goes. `held` are the
    numbers in the world."""

    def __init__(self, rng, mentioned, held):
        self.rng, self.mentioned, self.held, self.drawn = rng, mentioned, held, []

    def of(self, lo, hi):
        n = self.again((lo, hi))
        if n is None:
            n = self.fresh(lo, hi)
        self.drawn.append(((lo, hi), n))
        return n

    def pick(self, xs):
        return xs[self.rng.below(len(xs))] if xs else None

    def again(self, ends):
        """One drawn for a parameter of the same type. The world holds none of such a type, and there is no constant."""
        same = [n for of, n in self.drawn if of == ends]
        if self.rng.below(8) not in (2, 3) or not same:
            return None
        return same[-1] if self.rng.chance(1, 2) else self.pick(same)

    def fresh(self, lo, hi):
        way = self.rng.below(16)
        if way < 3:
            n = self.pick([lo, hi, lo + 1, hi - 1])
        elif way < 7:
            n = self.near()
        elif way < 10:
            low = 1 << self.rng.below(min(max((hi - lo).bit_length(), 1), 126))
            away = self.rng.between(low, 2 * low - 1)
            n = hi - away if hi <= 0 else max(lo, 0) + away
        else:
            n = self.rng.between(lo, hi)
        return n if n is not None and lo <= n <= hi else self.rng.between(lo, hi)

    def known(self):
        first = (0, 0, 1, 2)[self.rng.below(4)]
        all_ = [self.mentioned, self.held, [n for _, n in self.drawn]]
        return self.pick(next((ns for ns in all_[first:] + all_[:first] if ns), []))

    def near(self):
        n = self.known()
        way = self.rng.below(8)
        if way == 0:
            n -= self.known()
        elif way == 1:
            n *= self.rng.between(2, 50)
        elif way > 4:
            n += -1 if way == 5 else 1
        return n


def seed_for(base, name, index):
    base &= M64
    turned = ((base << 17) | (base >> 47)) & M64
    return Rng(fnv(name) ^ turned ^ ((index * GOLDEN) & M64)).word()


class Id(int):
    def __str__(self):
        return f"Id({int(self)})"


def fresh_id(seed, n):
    return 2**32 + (((n ^ (seed % 2**32)) * 0x9E3779B1) % 2**32)


KINDS = [("call", 4), ("ready", 4), ("advance", 2), ("again", 1), ("crash", 1)]


def choice(rng, view):
    """`view`: how many of each kind there are. The kind that happens next and which of it, or None."""
    weights = [(kind, weight if view.get(kind, 0) else 0) for kind, weight in KINDS]
    if not any(weight for kind, weight in weights if kind != "call"):
        return ("call", 0) if view.get("call", 0) else None
    at = rng.below(sum(weight for _, weight in weights))
    for kind, weight in weights:
        if at < weight:
            return kind, rng.one_of(view[kind]) if kind in ("ready", "again") else 0
        at -= weight


def duration(rng, pool):
    """A length of time near one that the program names."""
    how = rng.below(4)
    if how == 3:
        return rng.between(0, 2 * max(pool, default=0))
    length = pool[rng.below(len(pool))] if pool else 0
    return max(0, length + (0, 1, -1)[how])


def next_every(after, d):
    return (after // d + 1) * d


def next_tick(after, rate):
    k = -(-(after + 1) * rate // SECOND)
    return k * SECOND // rate


# ---- failures ----


class Fail(Exception):
    def __init__(self, name):
        super().__init__(name)
        self.name = name


class Stop(Exception):
    """The check ends here: no part of the program can handle it."""


# ---- the program ----


class Run:
    def __init__(self, task, key, number, args, attempt=1):
        self.task, self.key, self.number, self.args = task, key, number, args
        self.attempt, self.tries = attempt, 1
        self.wakes, self.began, self.strand = None, None, None
        self.ended = None
        # The runs it waits for, while it can do nothing else.
        self.waits = []
        # Of a call that a test made: one attempt.
        self.once = False


class Step:
    def __init__(self, act):
        self.act = act


class Called:
    """A task that has a run of its own, called by a task: made once, and then it is waited for."""

    def __init__(self, start):
        self.start, self.run = start, None


class Block:
    """`all` or `race`: strands of its own, and what they come to."""

    def __init__(self, world, bodies, names=None, until=None):
        self.world, self.names, self.until = world, names, until
        self.strands = [Strand(b) for b in bodies]

    def look(self):
        """Its outcome: ("ok", value) or ("fail", Fail), None while it is open."""
        for s in self.strands:
            s.refresh()
        ends = [s.end for s in self.strands]
        failed = [e for e in ends if e and e[0] == "fail"]
        passed = [e for e in ends if e and e[0] == "ok"]
        if self.names is not None:
            if failed:
                return failed[0]
            return ("ok", [e[1] for e in ends]) if len(passed) == len(ends) else None
        if passed:
            return passed[0]
        if len(failed) == len(ends):
            return failed[0]
        if self.until is not None and self.world.now >= self.until:
            return ("fail", Fail("Timeout"))
        return None


class Strand:
    """A body that runs until it wants a step or a block, and waits there."""

    def __init__(self, body):
        self.body, self.want, self.end = body, None, None
        self.go(("ok", None))

    def go(self, given):
        while True:
            try:
                self.want = self.body.throw(given[1]) if given[0] == "fail" else self.body.send(given[1])
            except StopIteration as stop:
                self.want, self.end = None, ("ok", stop.value)
                return
            except Fail as f:
                self.want, self.end = None, ("fail", f)
                return
            if isinstance(self.want, (Step, Called)):
                return
            given = self.want.look()
            if given is None:
                return

    def refresh(self):
        if isinstance(self.want, Block):
            outcome = self.want.look()
            if outcome:
                self.go(outcome)
        elif isinstance(self.want, Called) and self.want.run and self.want.run.ended:
            self.go(self.want.run.ended)

    def is_open(self):
        """Whether it could make a new step."""
        if self.end:
            return False
        if isinstance(self.want, Block):
            return any(s.is_open() for s in self.want.strands)
        return not (isinstance(self.want, Called) and self.want.run)

    def waits(self):
        """The runs it waits for, and until when at most."""
        if self.end or isinstance(self.want, Step):
            return [], None
        if isinstance(self.want, Called):
            return [self.want.run], None
        inner = [s.waits() for s in self.want.strands]
        untils = [u for _, u in inner] + [self.want.until]
        return [r for runs, _ in inner for r in runs], min((u for u in untils if u is not None), default=None)

    def step(self, pick):
        """One new step, and all that needs none after it."""
        if isinstance(self.want, Block):
            live = [s for s in self.want.strands if s.is_open()]
            live[pick(len(live))].step(pick)
            self.refresh()
            return
        try:
            if isinstance(self.want, Called):
                how = self.want.start()
                if how[0] != "ok":
                    self.want.run = how[1]
                    return
                given = how
            else:
                given = ("ok", self.want.act())
        except Fail as f:
            given = ("fail", f)
        except Crashed:
            return
        self.go(given)


class Crashed(Exception):
    """The call was made and nobody wrote down what came back."""


def promises(d):
    """Whether a task has a run of its own when a task calls it."""
    return "key" in d or bool(d.get("retry")) or d.get("within", (0, "report"))[1] != "report"


# How many calls are still to go wrong, by how.
FAULTS = ["conflicts", "drop_reply", "drop_request", "twice"]
KEPT = "log rows queue replies since ids words seed starts runs sent".split()


class World:
    """The states of a program and what is under way beside them."""

    def __init__(self, prog, seed):
        self.prog = prog
        self.decls = {d["name"]: d for d in prog["decls"]}
        self.now, self.commits = 0, 0
        self.log, self.rows, self.queue, self.replies, self.since, self.runs, self.dead = [], {}, [], {}, {}, {}, []
        self.seed, self.words, self.ids, self.starts = seed, seed, 0, 0
        self.timers = [
            {"rule": d["name"], "how": t, "due": self.next_due(t, 0)}
            for d in prog["decls"]
            for t in d.get("on", [])
            if t[0] != "event"
        ]
        # Of a test, not of a world: a child test starts without them.
        self.conflicts, self.drop_reply, self.drop_request, self.twice = 0, 0, 0, 0
        self.sent, self.answer = [], None
        # Of a trace: a run does one new step at a time, a delivery may come again, only traced timers fire.
        self.whole, self.steps, self.again, self.fires, self.answers = True, None, None, None, None

    @staticmethod
    def next_due(how, after):
        return (next_every if how[0] == "every" else next_tick)(after, how[1])

    def child(self):
        w = World(self.prog, 0)
        for name in KEPT + ["now", "commits", "dead", "timers", *FAULTS]:
            setattr(w, name, copy.copy(getattr(self, name)))
        w.timers = [dict(t) for t in self.timers]
        # Only a test asks what was sent, so it is a record and begins anew.
        w.sent = []
        return w

    # -- expressions --

    def value(self, env, e):
        if isinstance(e, bool) or isinstance(e, int):
            return e
        if isinstance(e, str):
            return env[e]
        op, args = e[0], e[1:]
        if op == "now":
            return self.now
        if op == "seen":
            return len(self.log)
        if op == "attempt":
            return env["run"].attempt
        if op == "is":
            row = self.rows.get(self.value(env, args[0]))
            if row is None:
                raise Fail("Missing")
            return row == args[1]
        if op == "has":
            return self.value(env, args[0]) in self.rows
        if op == "not":
            return not self.value(env, args[0])
        a, b = (self.value(env, x) for x in args)
        return {"add": lambda: a + b, "lt": lambda: a < b, "eq": lambda: a == b}[op]()

    def text(self, env, template):
        def part(m):
            name = m.group(1)
            return str(self.value(env, [name] if name in ("now", "seen", "attempt") else name))

        return re.sub(r"\{(\w+)\}", part, template)

    # -- rules --

    def saved(self):
        return {name: copy.copy(getattr(self, name)) for name in KEPT}

    def back(self, saved):
        for name, v in saved.items():
            setattr(self, name, copy.copy(v))

    def call(self, name, args):
        """A call that joins whatever commit it is in."""
        saved = self.saved()
        try:
            return self.called(self.decls[name], args)
        except Fail:
            self.back(saved)
            raise

    @staticmethod
    def bound(d, args):
        """The parameters by name, each inside its type."""
        for p, v in zip(d["params"], args, strict=True):
            if not p[1][0] <= v <= p[1][1]:
                raise Stop("E-CLAIM")
        return dict(zip([p[0] for p in d["params"]], args))

    def called(self, d, args):
        env = self.bound(d, args)
        self.admit(d, env, "access")
        known = self.replies.get(d["name"], {})
        if "key" in d:
            key = self.key(d, env)
            if key in known:
                first, reply = known[key]
                if first != args:
                    raise Fail("KeyReused")
                return reply
        self.admit(d, env, "guards")
        reply = self.body(d, env)
        if "key" in d:
            self.replies = {**self.replies, d["name"]: {**self.replies.get(d["name"], {}), key: (args, reply)}}
        return reply

    def key(self, d, env):
        return self.value(env, d["key"])

    def admit(self, d, env, kind):
        for cond, error in d.get(kind, []):
            try:
                holds = self.value(env, cond)
            except Fail:
                holds = False
            if not holds:
                raise Fail(error or "NotFound")

    def body(self, d, env):
        # A rule has no step to wait for: what it asks for it gets at once.
        ops = self.ops(d, env)
        given = None
        while True:
            try:
                want = ops.send(given)
            except StopIteration as stop:
                return stop.value
            given = want.act()

    def ops(self, d, env, body=None):
        """The statements of a body. It gives the value of its `return`; it yields every step."""
        for op in d["body"] if body is None else body:
            what, args = op[0], op[1:]
            if what == "log":
                self.log.append(self.text(env, args[0]))
            elif what == "fail":
                raise Fail(args[0])
            elif what == "return":
                return self.value(env, args[0])
            elif what == "if":
                then = args[1] if self.value(env, args[0]) else args[2]
                gave = yield from self.ops(d, env, then)
                if gave is not None:
                    return gave
            elif what == "while":
                while self.value(env, args[0]):
                    yield from self.ops(d, env, args[1])
            elif what == "look":
                env[args[0]] = len(self.log)
            elif what == "emit":
                self.emit(args[0], [self.value(env, a) for a in args[1]])
            elif what in ("put", "move", "drop"):
                self.write(d["name"], what, self.value(env, args[0]), args[1] if len(args) > 1 else None)
            elif what == "let":
                env[args[0]] = yield from self.expr(d, env, args[1])
            elif what == "do":
                yield from self.expr(d, env, args[0])
            elif what == "all":
                bodies = [self.expr(d, env, e) for e in args[1]]
                got = yield Block(self, bodies, names=args[0])
                env.update(zip(args[0], got))
            else:
                raise ValueError(op)
        return None

    def expr(self, d, env, e):
        """A call: its value. It yields its steps."""
        what, args = e[0], e[1:]
        if what == "else":
            try:
                return (yield from self.expr(d, env, args[0]))
            except Fail:
                if args[1] in d.get("errors", []):
                    raise Fail(args[1]) from None
                return self.value(env, args[1])
        if what == "race":
            bodies = [self.expr(d, env, b) for b in args[0]]
            until = None if args[1] is None else self.now + args[1]
            return (yield Block(self, bodies, until=until))
        if what == "call":
            values = [self.value(env, a) for a in args[1]]
            if self.decls[args[0]]["kind"] == "task":
                inner = self.decls[args[0]]
                if promises(inner):
                    return (yield Called(lambda: self.commit(lambda: self.start(args[0], values))))
                # Inline: its steps are steps of this run.
                return (yield from self.inline(inner, self.bound(inner, values)))
            if d["kind"] == "task":
                return (yield Step(lambda: self.outcome(args[0], values)))
            return self.call(args[0], values)
        # The arguments are no step: they are evaluated when the step is reached, which may be before it is made.
        given = {"start": args[1:], "send": [args], "ask": [args], "sure": [args], "jot": [args]}.get(what, [[]])
        given = [self.value(env, a) for a in given[0]]
        acts = {
            "start": lambda: self.start(args[0], given) and None,
            "now": lambda: self.now,
            "id": self.fresh,
            "int": lambda: self.random_int(*args),
            "under": lambda: self.random_int(args[0], args[1] - 1),
            "token": self.token,
            "send": lambda: self.outside(given[0], what),
            "ask": lambda: self.outside(given[0], what),
            "sure": lambda: self.outside(given[0], what),
            "jot": lambda: self.jot(given[0]),
        }
        act = acts[what]
        if d["kind"] == "task" and what == "start":
            return (yield Step(lambda: self.commit(act)))
        return (yield Step(act))

    def inline(self, d, env):
        self.admit(d, env, "access")
        self.admit(d, env, "guards")
        return (yield from self.ops(d, env))

    # -- commits --

    def commit(self, act):
        """All of `act` or nothing, from outside every rule."""
        saved = self.saved()
        try:
            given = act()
        except Fail:
            self.back(saved)
            raise
        runs = min(self.conflicts, CONFLICTS)
        self.conflicts -= runs
        if runs == CONFLICTS:
            self.back(saved)
            raise Fail("Contended")
        self.commits += 1
        return given

    def outcome(self, name, args, timer=False):
        """A call from outside every rule, and the step it is in a trace."""
        before = (list(self.log), dict(self.rows), len(self.ready()))
        try:
            reply = self.commit(lambda: self.call(name, args))
        except Fail as f:
            self.recorded(name, args, ("fail", f))
            raise
        if not timer or before != (self.log, self.rows, len(self.ready())):
            self.recorded(name, args, ("ok", reply))
        return reply

    def recorded(self, name, args, reply):
        if self.steps is not None:
            self.steps.append((name, args, reply))

    # -- chance --

    def fresh(self):
        self.ids += 1
        return Id(fresh_id(self.seed, self.ids - 1))

    def random_int(self, lo, hi):
        if hi < lo:
            raise Stop("E-CLAIM")
        rng = Rng(self.words)
        high = rng.word()
        n = lo + ((high << 64) | rng.word()) % (hi - lo + 1)
        self.words = rng.state
        return n

    def token(self):
        rng = Rng(self.words)
        high = rng.word()
        text = f"{(high << 64) | rng.word():032x}"
        self.words = rng.state
        return text

    # -- flows --

    def write(self, rule, what, key, to):
        flow = self.prog.get("flow")
        old = self.rows.get(key)
        if what == "drop":
            self.rows.pop(key, None)
            self.since.pop(key, None)
            return
        if what == "move" and old is None:
            raise Fail("Missing")
        if flow and old is not None and (what == "move" or old != to):
            if not any(e.get("via") == rule and (e["from"], e["to"]) == (old, to) for e in flow):
                raise Fail("IllegalMove")
            self.since[key] = self.now
        elif old is None:
            self.since[key] = self.now
        self.rows[key] = to

    def expire(self, index, key):
        edge = self.prog["flow"][index]
        self.rows[key], self.since[key] = edge["to"], self.now
        self.commits += 1
        self.recorded(("deadline", index), [key], ("ok", None))

    # -- the queue --

    def emit(self, event, args):
        for d in self.prog["decls"]:
            if ["event", event] in d.get("on", []):
                names = self.prog["events"][event]
                given = [args[names.index(p[0])] if p[0] in names else None for p in d["params"]]
                self.queue.append({"commit": self.commits, "to": d["name"], "args": given, "event": True})

    def ready(self):
        """What may run now: the first of each lane in the order asked, then the runs that neither sleep nor wait."""
        lanes, heads = set(), []
        for item in self.queue:
            lane = (item["commit"], item["to"])
            if lane not in lanes:
                lanes.add(lane)
                heads.append(item)
        runs = [r for by_key in self.runs.values() for r in by_key.values()]
        runs = [r for r in runs if not r.ended and r.wakes is None and not r.waits]
        return heads + sorted(runs, key=lambda r: r.number)

    def perform(self, thing, pick):
        if isinstance(thing, Run):
            return self.advance_run(thing, pick)
        self.queue.remove(thing)
        if self.again is not None and thing["event"]:
            lane = (thing["commit"], thing["to"])
            self.again = [i for i in self.again if (i["commit"], i["to"]) != lane] + [thing]
        self.deliver(thing)

    def deliver(self, item):
        d, env = self.decls[item["to"]], {}
        for p, v in zip(d["params"], item["args"]):
            # What the event does not give has its default, which may name the parameters before it.
            env[p[0]] = self.value(env, p[2]) if v is None else v
        args = list(env.values())
        try:
            if d["kind"] == "task":
                self.begin(d["name"], args)
            else:
                self.outcome(d["name"], args)
        except Fail:
            pass

    def begin(self, name, args):
        """A start from outside every rule."""
        try:
            how = self.commit(lambda: self.start(name, args))
        except Fail as f:
            self.recorded(name, args, ("fail", f))
            raise
        if how[0] == "ok":
            self.recorded(name, args, how)

    def settle(self, pick):
        for _ in range(SETTLE):
            ready = self.ready()
            if not ready:
                return
            self.perform(ready[pick(len(ready))], pick)
        raise Stop("E-RUNTIME")

    # -- runs --

    def start(self, name, args):
        """In a commit. ("ok", reply) when it is done already, else ("began", run) or ("joined", run)."""
        d = self.decls[name]
        env = self.bound(d, args)
        # Who may not start it takes no key, and learns of none.
        self.admit(d, env, "access")
        number, attempt = self.starts, 1
        key = self.key(d, env) if "key" in d else f"#{number}"
        known = self.runs.get(name, {}).get(key)
        if known:
            if known.args != args:
                raise Fail("KeyReused")
            if not known.ended:
                return ("joined", known)
            if known.ended[0] == "ok":
                return known.ended
            attempt = known.attempt + 1
        self.starts += 1
        run = Run(name, key, number, args, attempt)
        self.keep(run)
        return ("began", run)

    def keep(self, run):
        self.runs = {**self.runs, run.task: {**self.runs.get(run.task, {}), run.key: run}}

    def strand(self, run):
        d = self.decls[run.task]
        return Strand(self.inline(d, {**self.bound(d, run.args), "run": run}))

    def advance_run(self, run, pick):
        """The whole attempt, or one new step of it."""
        d = self.decls[run.task]
        if run.strand is None:
            run.began, run.strand = self.now, self.strand(run)
        run.strand.refresh()
        while not run.strand.end:
            if not run.strand.is_open():
                self.wait(run)
                return
            limit = d.get("within")
            if limit and self.now - run.began > limit[0] and limit[1] != "report":
                run.strand.end = ("ok", None) if limit[1] == "stop" else ("fail", Fail("Overrun"))
                break
            run.strand.step(pick)
            if not self.whole:
                break
        if run.strand.end:
            self.attempt_over(d, run, run.strand.end)
        elif not run.strand.is_open():
            self.wait(run)

    def wait(self, run):
        run.waits, run.wakes = run.strand.waits()
        # Does anything it waits for, or that one waits for, still go on?
        seen, todo = [], [run]
        while todo:
            at = todo.pop()
            if at.wakes is not None or not at.waits:
                return
            seen.append(at)
            todo += [r for r in at.waits if r not in seen]
        raise Stop("F-BLOCKED")

    def attempt_over(self, d, run, end):
        run.strand = None
        if run.once:
            dead = self.dead
            self.over(d, run, end)
            if end[0] == "fail":
                self.dead = dead
            return
        if end[0] == "fail":
            clauses = d.get("retry", [])
            clause = next((c for c in clauses if c.get("on") in (None, end[1].name)), None)
            if clause and run.tries < clause["tries"]:
                wait = self.backoff(clause.get("backoff"), run.tries)
                run.wakes = self.now + wait if wait else None
                run.attempt, run.tries = run.attempt + 1, run.tries + 1
                return
            named = [c["exhausted"] for c in ([clause] if clause else []) + clauses if c.get("exhausted")]
            if named:
                env = self.bound(d, run.args)
                args = [env[p[0]] for p in self.decls[named[0]]["params"]]
                self.queue.append({"commit": self.commits, "to": named[0], "args": args, "event": False})
        self.over(d, run, end)
        if end[0] == "fail":
            self.dead = self.dead + [(run.task, run.key, run.attempt, end[1].name, self.now)]
        self.commits += 1
        self.recorded(run.task, run.args, end)

    def over(self, d, run, end):
        """The run has ended: a key keeps how, and whoever waits for it looks."""
        run.ended = end
        for by_key in self.runs.values():
            for r in by_key.values():
                if run in r.waits:
                    r.waits, r.wakes = [], None
        self.dead = [x for x in self.dead if x[:2] != (run.task, run.key)]
        if "key" in d:
            self.keep(run)
        else:
            self.runs = {**self.runs, run.task: {k: r for k, r in self.runs.get(run.task, {}).items() if k != run.key}}

    @staticmethod
    def backoff(how, tries):
        if how == "exponential":
            return min(2 ** (tries - 1), 3600) * SECOND
        return how or 0

    def direct(self, name, args, pick):
        """A test calls a task: one attempt, or what the run that lives comes to."""
        d = self.decls[name]
        env = self.bound(d, args)
        self.admit(d, env, "access")
        known = self.runs.get(name, {}).get(self.key(d, env)) if "key" in d else None
        if known and known.args != args:
            raise Fail("KeyReused")
        if known and not known.ended:
            return self.awaited(known, pick)
        if known and known.ended[0] == "ok":
            return known.ended[1]
        run = Run(name, self.key(d, env) if "key" in d else f"#{self.starts}", self.starts, args)
        self.starts += 1
        run.attempt = known.attempt + 1 if known else 1
        run.once = True
        self.keep(run)
        self.advance_run(run, pick)
        return self.awaited(run, pick)

    def awaited(self, run, pick):
        """How the run ended. Until then all that is ready runs, and then the first thing that is due happens."""
        while not run.ended:
            self.settle(pick)
            if not run.ended:
                self.first_due(self.due(), pick)
        if run.ended[0] == "fail":
            raise run.ended[1]
        return run.ended[1]

    # -- the outside --

    def jot(self, n):
        """A part of the rule that calls it, so nothing of it is lost, and it goes when the rule does."""
        self.sent = self.sent + [n]

    def outside(self, n, what):
        kept, loses = what == "send", what != "sure"
        how = self.answers(loses) if self.answers else self.fault() if loses else "reply"
        if how.startswith("lose") and not loses:
            how = "reply"
        if how == "lose request":
            raise Fail("Unreachable")
        times = 2 if how == "twice" else 1
        self.sent = self.sent + [n] * (times if kept else 0)
        if how == "crash":
            raise Crashed
        if how == "lose reply":
            raise Fail("Unreachable")
        return None if kept else n + (1000 if loses else 2000)

    def fault(self):
        for name, how in (("drop_request", "lose request"), ("drop_reply", "lose reply"), ("twice", "twice")):
            left = getattr(self, name)
            if left:
                setattr(self, name, left - 1)
                return how
        return "reply"

    # -- time --

    def due(self, timers=True):
        """What falls due: (time, place in the source, which of it, what to do), the earliest first."""
        order = {d["name"]: i for i, d in enumerate(self.prog["decls"])}
        found = []
        if timers:
            for i, t in enumerate(self.timers):
                if self.fires is None or t["rule"] in self.fires:
                    found.append((t["due"], (order[t["rule"]], 1, 0), i, lambda t=t: self.fire(t)))
        flow_at = self.prog.get("flow_at", len(order))
        for i, edge in enumerate(self.prog.get("flow", [])):
            if "after" in edge:
                for key, at in self.since.items():
                    if self.rows[key] == edge["from"]:
                        act = lambda i=i, key=key: self.expire(i, key)
                        found.append((at + edge["after"], (flow_at, 0, i), key, act))
        for by_key in self.runs.values():
            for r in by_key.values():
                if not r.ended and r.wakes is not None:
                    found.append((r.wakes, (order[r.task], 1, 1), r.number, lambda r=r: self.wake(r)))
        return sorted(found, key=lambda x: x[:3])

    def fire(self, timer):
        timer["due"] = self.next_due(timer["how"], timer["due"])
        try:
            if self.decls[timer["rule"]]["kind"] == "task":
                self.begin(timer["rule"], [])
            else:
                self.outcome(timer["rule"], [], timer=True)
        except Fail:
            pass

    def wake(self, run):
        run.waits, run.wakes = [], None

    def advance(self, d, pick):
        if d < 0:
            raise Stop("E-CLAIM")
        target, fell = self.now + d, 0
        while True:
            due = self.due()
            if not due or due[0][0] > target:
                break
            self.first_due(due, pick)
            self.settle(pick)
            fell += 1
            if self.steps is not None and fell == FALLEN:
                return
        self.at(target)

    def first_due(self, due, pick):
        """A test has one story, a trace has both."""
        tied = [d for d in due if d[0] == due[0][0]]
        at, _, _, act = tied[0 if self.steps is None else pick(len(tied))]
        self.now = max(self.now, at)
        act()

    def at(self, t):
        if t < 0:
            raise Stop("E-CLAIM")
        self.now = t
        for timer in self.timers:
            timer["due"] = self.next_due(timer["how"], t)

    def drain(self, pick):
        self.settle(pick)
        while any(r.wakes is not None and not r.ended for by_key in self.runs.values() for r in by_key.values()):
            at, _, _, act = self.due(timers=False)[0]
            self.now = max(self.now, at)
            act()
            self.settle(pick)
        self.at(self.now)
