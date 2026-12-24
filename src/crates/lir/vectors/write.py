#!/usr/bin/env python3
"""Writes the vectors: `draws.tsv`, `digests.tsv`, and each program of `programs.py` as `world/<name>.slg` and
`world/<name>.json`, with what `model.py` says of it; those of `AHEAD` the same into `ahead/`, with digests of their own.
Run it without arguments; a second run changes nothing.

    python3 write.py
"""
import json
import pathlib
import re

from model import Rng, choice, duration, fresh_id, next_every, next_tick, seed_for
from programs import AHEAD, PROGRAMS
from runs import (STEPS, Tests, atoms, calls_out, digest, lengths, mentioned, planned, reads_clock, said, show, show_rows,
                  starts, timed, trace_zero, uses_rows)

HERE = pathlib.Path(__file__).parent
WRITES = {"log", "put", "move", "drop", "emit"}
# What a law says of its trace. All of them hold.
LAWS = {
    "counts": "t.states.size == t.steps.size + 1",
    "tells": 't.steps.all(s => s.after.log.last == "now {s.at.div(1ns, floor)}")',
    "still": "t.steps.all(s => s.at == 0s)",
    "placed": "t.steps.all(s => s.at > 172800000000000ns implies s.after.rows.values.all(r => r.status != B))",
}


# ---- spec-lang ----


def expr(e, names=None, task=False):
    if isinstance(e, bool):
        return "true" if e else "false"
    if isinstance(e, int):
        return str(e) if e >= 0 else f"({e})"
    if isinstance(e, str):
        return (names or {}).get(e, e)
    op, args = e[0], [expr(a, names) if not isinstance(a, str) or e[0] != "is" or i == 0 else a
                      for i, a in enumerate(e[1:])]
    return {
        "now": lambda: "now().div(1ns, floor)",
        "seen": lambda: "log.size",
        "is": lambda: f"rows[{args[0]}].status == {args[1]}",
        "has": lambda: f"{args[0]} in rows",
        "not": lambda: f"not {args[0]}",
        "add": lambda: f"{args[0]} + {args[1]}",
        "lt": lambda: f"{args[0]} < {args[1]}",
        "eq": lambda: f"{args[0]} == {args[1]}",
    }[op]()


def template(t, names):
    def part(m):
        name = m.group(1)
        return "{" + expr([name] if name in ("now", "seen") else name, names) + "}"

    return '"' + re.sub(r"\{(\w+)\}", part, t) + '"'


class Source:
    def __init__(self, prog):
        named = [x["name"] for x in prog["decls"] + prog["tests"] + prog.get("laws", [])] + [*prog.get("events", {})]
        assert len(named) == len(set(named)), "a name is one thing"
        for d in prog["decls"]:
            assert d["kind"] == "rule" or not WRITES & set(atoms(d["body"])), f"{d['name']}: a task writes through rules"
        self.prog, self.decls = prog, {d["name"]: d for d in prog["decls"]}

    def args(self, name, values):
        names = self.prog.get("events", {}).get(name) or [p[0] for p in self.decls[name]["params"]]
        return ", ".join(v if i == 0 else f"{names[i]}: {v}" for i, v in enumerate(values))

    def call(self, e, names):
        what, args = e[0], e[1:]
        if what == "else":
            return f"{self.call(args[0], names)} else {expr(args[1], names)}"
        if what == "race":
            ends = [] if args[1] is None else [f"timeout({args[1]}ns)"]
            return "race(" + ", ".join([self.call(b, names) for b in args[0]] + ends) + ")"
        if what == "call":
            return f"{args[0]}({self.args(args[0], [expr(a, names) for a in args[1]])})"
        if what == "start":
            return f"{args[0]}.start({self.args(args[0], [expr(a, names) for a in args[1]])})"
        return {
            "now": lambda: "now().div(1ns, floor)",
            "id": lambda: "Id.fresh()",
            "int": lambda: f"random.int({args[0]}..={args[1]})",
            "under": lambda: f"random.int({args[0]}..<{args[1]})",
            "token": lambda: "random.token()",
            "send": lambda: f"wire.send({expr(args[0], names)})",
            "jot": lambda: f"wire.jot({expr(args[0], names)})",
            "ask": lambda: f"wire.ask({expr(args[0], names)})",
            "sure": lambda: f"wire.sure({expr(args[0], names)})",
        }[what]()

    def body(self, ops, names, pad):
        out = []
        for op in ops:
            what, args = op[0], op[1:]
            if what == "log":
                out.append(f"log.push({template(args[0], names)});")
            elif what == "fail":
                out.append(f"fail {args[0]};")
            elif what == "return":
                out.append(f"return {expr(args[0], names)};")
            elif what == "if" and args[1]:
                then = self.block(args[1], names, pad)
                other = f" else {self.block(args[2], names, pad)}" if args[2] else ""
                out.append(f"if {expr(args[0], names)} {then}{other}")
            elif what == "if":
                out.append(f"if not ({expr(args[0], names)}) {self.block(args[2], names, pad)}")
            elif what == "while":
                out.append(f"while {expr(args[0], names)} {self.block(args[1], names, pad)}")
            elif what == "look":
                out.append(f"let {args[0]} = log.size;")
            elif what == "emit":
                out.append(f"{args[0]}.emit({self.args(args[0], [expr(a, names) for a in args[1]])});")
            elif what == "put":
                out.append(f"rows[{expr(args[0], names)}] = Row({args[1]});")
            elif what == "move":
                out.append(f"rows[{expr(args[0], names)}].status = {args[1]};")
            elif what == "drop":
                out.append(f"rows.remove({expr(args[0], names)});")
            elif what == "let":
                of = ": Id[Thing]" if args[1][0] == "id" else ""
                out.append(f"let {args[0]}{of} = {self.call(args[1], names)};")
            elif what == "do":
                out.append(f"{self.call(args[0], names)};")
            elif what == "all":
                got = "all_" + "_".join(args[0])
                branches = ", ".join(f"{n}: {self.call(e, names)}" for n, e in zip(args[0], args[1]))
                out.append(f"let {got} = all({branches});")
                names.update({n: f"{got}.{n}" for n in args[0]})
        return [pad + line for line in out]

    def block(self, ops, names, pad):
        return "{\n" + "\n".join(self.body(ops, dict(names), pad + "  ")) + f"\n{pad}}}"

    def decl(self, d):
        notes = []
        for t in d.get("on", []):
            notes.append(f"@on({t[1]})" if t[0] == "event" else
                         f"@on({'every' if t[0] == 'every' else 'tick'}({t[1]}{'ns' if t[0] == 'every' else 'Hz'}))")
        for note in ("access", "guards"):
            clauses = [f"{expr(c)}{f' else {e}' if e else ''}" for c, e in d.get(note, [])]
            if clauses:
                notes.append(f"@{note.removesuffix('s') if note == 'guards' else note}({', '.join(clauses)})")
        acts = {"call", "start", "send", "ask", "sure"} & {x for x in atoms(d["body"]) if isinstance(x, str)}
        if acts and any(r["tries"] > 1 for r in d.get("retry", [])):
            notes.append('@assume("every try leaves its lines")')
        if "key" in d:
            notes.append(f"@idempotent({expr(d['key'])})")
        for r in d.get("retry", []):
            how = r.get("backoff")
            more = [str(r["tries"])] + ([f"on: {r['on']}"] if "on" in r else [])
            more += [f"backoff: {how if isinstance(how, str) else f'{how}ns'}"] if how else []
            notes.append(f"@retry({', '.join(more + ([f'exhausted: {r['exhausted']}'] if r.get('exhausted') else []))})")
        if "within" in d:
            notes.append(f"@within({d['within'][0]}ns, over: {d['within'][1]})")
        if d.get("pub"):
            notes.append(f"@uses({', '.join(sorted(self.effects(d['name'], set())))})")
        params = ", ".join(f"{n}: {lo}..={hi}" + "".join(f" = {expr(e)}" for e in more) for n, (lo, hi), *more in d["params"])
        lines = self.body(d["body"], {}, "  ")
        returns = " -> Int" if any(op[0] == "return" for op in d["body"]) else ""
        return "\n".join(notes + [f"{'pub ' if d.get('pub') else ''}{d['kind']} {d['name']}({params}){returns} = {{"] + lines + ["}"])

    def effects(self, name, seen):
        """The labels of what a declaration and all it calls do, for its `@uses`."""
        d, found = self.decls[name], set()
        if name in seen:
            return found
        seen.add(name)
        words = {x for x in atoms([d[k] for k in ("body", "access", "guards", "key") if k in d]) if isinstance(x, str)}
        if {"put", "move", "drop"} & words:
            found.add("rows.write")
        elif {"is", "has"} & words:
            found.add("rows.read")
        if "log" in words:
            found.add("log.write")
        elif {"seen", "look"} & words:
            found.add("log.read")
        found |= {"clock.read"} if reads_clock({k: v for k, v in d.items() if k != "on"}) else set()
        found |= {"random.read"} if {"id", "int", "under", "token"} & words else set()
        found |= {"wire.call"} if {"send", "ask", "sure", "jot"} & words else set()
        found |= {f"{e}.emit" for e in said(self.prog, name, ["emit"])}
        for other in said(self.prog, name, ["call"]):
            found |= self.effects(other, seen)
        return found - {f"{s}.read" for s in ("rows", "log") if f"{s}.write" in found}

    def write(self, checks):
        prog = self.prog
        out = [f"// {prog['about']}\n// Written by `../write.py`. Every value here is what `../model.py` says, not what the toolchain does.\n"]
        if "wire." in "".join(self.decl(d) for d in prog["decls"]) or any("sent" in str(t) for t in prog["tests"]):
            out.append("use wire;\n")
        out.append("state log: List[Text];\n")
        if uses_rows(prog):
            out.append("type Status = A | B | C;\ntype Row(status: Status);\nstate rows: Map[Int, Row];\n")
        for name, params in prog.get("events", {}).items():
            out.append(f"event {name}({', '.join(f'{p}: Int' for p in params)});\n")
        decls = [self.decl(d) + "\n" for d in prog["decls"]]
        flow_at = prog.get("flow_at", len(decls))
        out += decls[:flow_at] + self.flow() + decls[flow_at:]
        out += [self.test(t, checks) for t in prog["tests"]]
        for law in prog.get("laws", []):
            named = " | ".join(law["trace"])
            says = LAWS[law["says"]]
            if law.get("beside"):
                said = f"{says} and\n  {says.replace('t.', 'u.')}"
                out.append(f"law {law['name']}(t: Trace[{named}], u: Trace[{named}]) =\n  {said};\n")
            else:
                out.append(f"law {law['name']}(t: Trace[{named}]) = {says};\n")
        return "\n".join(out)

    def flow(self):
        if "flow" not in self.prog:
            return []
        edges = [f"@edge({e['from']} -> {e['to']}, " + (f"via: {e['via']})" if "via" in e else f"after: {e['after']}ns)")
                 for e in self.prog["flow"]]
        return ["\n".join(edges) + "\nflow Life(at: Row.status);\n"]

    def test(self, t, checks):
        lines, world, said = checks.run(t["name"])
        given = []
        for g in t["given"]:
            given.append(g[1] if g[0] == "test" else f"rows -> {show_rows(g[1])}" if g[0] == "rows" else self.step(g))
        out = [f"@given({', '.join(given)})"] if given else []
        out.append(f"test {t['name']} = {{")
        size = len(checks.run(t["given"][0][1])[1].log) if given and t["given"][0][0] == "test" else 0
        for step, gave, new in said:
            subject = self.step(step)
            if gave and gave[0] == "stop":
                out += [f"  // {gave[1]}: the test ends here.", f"  {subject};"]
                continue
            reply = "" if gave is None else f" -> {show(gave[1])}" if gave[0] == "ok" else f" -> fail {gave[1].name}"
            out.append(f"  {subject}{reply};")
            size += len(new)
            out.append(f"  log.drop({size - len(new)}) -> {show(new)};" if new else f"  log.size -> {size};")
        if world and uses_rows(self.prog):
            out.append(f"  rows -> {show_rows(world.rows)};")
        return "\n".join(out + ["}"]) + "\n"

    def step(self, step):
        what, args = step[0], step[1:]
        named = lambda: self.args(args[0], [show(a) for a in args[1]])
        return {
            "call": lambda: f"{args[0]}({named()})",
            "start": lambda: f"{args[0]}.start({named()})",
            "advance": lambda: f"clock.advance({args[0]}ns)" if args[0] >= 0 else f"clock.advance(0s - {-args[0]}ns)",
            "at": lambda: f"clock.at({args[0]}ns)" if args[0] >= 0 else f"clock.at(0s - {-args[0]}ns)",
            "drain": lambda: "tasks.drain()",
            "seed": lambda: f"random.seed({args[0]})",
            "conflict": lambda: f"store.conflict({args[0]})",
            "drop": lambda: f"net.drop({args[0]}, leg: {args[1]})",
            "duplicate": lambda: f"net.duplicate({args[0]})",
            "sent": lambda: "wire.sent",
            "dead": lambda: 'tasks.dead.map("{it.task} {it.key} {it.attempt} {it.error} {it.at.div(1ns, floor)}")',
        }[what]()


# ---- functions ----


def draws():
    """name, arguments, result: one line for each."""
    seeds = [0, 1, 7, 2**63, 2**64 - 1]
    for seed in seeds:
        rng = Rng(seed)
        for k in range(3):
            yield "word", [seed, k], rng.word()
    for name in ["", "clock.w1", "clock.t()#order", "é😀"]:
        for base in [0, 7, 2**64 - 1]:
            for index in [0, 1, 199]:
                yield "seed_for", [base, name, index], seed_for(base, name, index)
    for lo, hi in [(0, 0), (1, 6), (-5, 5), (-(2**127), 2**127 - 1), (0, 2**100)]:
        for seed in seeds:
            yield "between", [seed, lo, hi], Rng(seed).between(lo, hi)
    for seed in range(6):
        for n in [1, 2, 3, 10]:
            yield "one_of", [seed, n], Rng(seed).one_of(n)
    for seed in [0, 1, 2**32 - 1, 2**64 - 1, seed_for(0, "clock.t()#world", 0)]:
        for n in [0, 1, 2, 1000, 2**32 - 1]:
            yield "id", [seed, n], fresh_id(seed, n)
    for d in [1, 7, 10**9, 6 * 3600 * 10**9]:
        for after in [0, 1, d - 1, d, d + 1, 10 * d, 10**15]:
            yield "every", [after, d], next_every(after, d)
    for rate in [1, 3, 7, 30, 60, 1000]:
        for after in [0, 1, 333_333_332, 333_333_333, 999_999_999, 10**9, 3600 * 10**9 + 5]:
            yield "tick", [after, rate], next_tick(after, rate)
    views = [(1, 0, 0, 0, 0), (0, 0, 0, 0, 0), (1, 3, 0, 1, 0), (0, 2, 1, 0, 1), (2, 1, 1, 4, 1), (0, 0, 1, 0, 0), (1, 0, 0, 0, 1)]
    for view in views:
        for seed in range(12):
            names = ("call", "ready", "advance", "again", "crash")
            got = choice(Rng(seed), dict(zip(names, view)))
            yield "choice", [seed, *view], "none" if got is None else f"{got[0]} {got[1]}"
    for pool in [[], [0], [0, 10**9, 3600 * 10**9]]:
        for seed in range(12):
            yield "duration", [seed, ",".join(map(str, pool))], duration(Rng(seed), pool)


def main():
    rows = ["\t".join([name, *map(str, args), str(result)]) for name, args, result in draws()]
    (HERE / "draws.tsv").write_text("\n".join(rows) + "\n")
    write_programs(PROGRAMS, HERE / "world", HERE / "digests.tsv", HERE / "planned.tsv")
    write_programs(AHEAD, HERE / "ahead", HERE / "ahead" / "digests.tsv", HERE / "ahead" / "planned.tsv")


def write_programs(programs, folder, table, of_faults):
    folder.mkdir(exist_ok=True)
    digests, faults = [], []
    for prog in programs:
        checks = Tests(prog)
        source = Source(prog)
        written = "\n".join(source.flow() + [source.decl(d) for d in prog["decls"]])
        assert set(lengths(prog)) == {0} | {int(n) for n in re.findall(r"(\d+)ns", written)}, prog["name"]
        (folder / f"{prog['name']}.slg").write_text(source.write(checks))
        (folder / f"{prog['name']}.json").write_text(as_json(prog, checks))
        for t in prog["tests"]:
            lines, _, said = checks.run(t["name"])
            end = digest(lines) if lines is not None else f"fail {said[-1][1][1]}"
            digests.append(f"{prog['name']}.{t['name']}\t{end}")
        for law in prog.get("laws", []):
            digests.append(f"{prog['name']}.{law['name']}\t{digest(trace_zero(prog, law))}")
            if out := not law.get("beside") and calls_out(prog, law):
                both = digest(trace_zero(prog, law) + planned(prog, law))
                faults.append(f"{prog['name']}.{law['name']}\t{' '.join(out)}\t{both}")
    table.write_text("\n".join(digests) + "\n")
    if faults:
        of_faults.write_text("\n".join(faults) + "\n")


def as_json(prog, checks):
    """The program, each test with what its steps give."""
    out = {k: v for k, v in prog.items() if k not in ("tests", "laws")}
    out["durations"] = lengths(prog)
    out["laws"] = [
        {**law, "timed": timed(prog, law), "starts": starts(prog, law), "mentions": mentioned(prog, law)}
        for law in prog.get("laws", [])
    ]
    out["tests"] = []
    for t in prog["tests"]:
        steps = []
        for step, gave, new in checks.run(t["name"])[2]:
            reply = None if gave is None else [gave[0], gave[1] if gave[0] != "fail" else gave[1].name]
            steps.append({"do": step, "gives": reply, "log": new})
        given = [[g[0], sorted(g[1].items())] if g[0] == "rows" else list(g) for g in t["given"]]
        out["tests"].append({"name": t["name"], "given": given, "steps": steps})
    lines = ",\n".join(f' {json.dumps(k)}: {_lines(v)}' for k, v in out.items())
    return "{\n" + lines + "\n}\n"


def _lines(v):
    if isinstance(v, list) and v and isinstance(v[0], dict):
        return "[\n" + ",\n".join(f"  {json.dumps(x, ensure_ascii=False)}" for x in v) + "\n ]"
    return json.dumps(v, ensure_ascii=False)


if __name__ == "__main__":
    assert STEPS == 40
    main()
