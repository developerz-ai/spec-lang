"""The programs of the vectors, as data: one per paragraph of `../README.md`, "The world".

A declaration is a rule or a task; its body is a list of statements, `[what, ...]`. `write.py` shows what each is in
spec-lang. Every number of time is in nanoseconds. The laws say nothing: their digest is the trace they ran on.
"""

S = 10**9
R3, R9, ANY = (0, 3), (0, 9), (0, 10**18)


def rule(name, params, body, **notes):
    return {"kind": "rule", "name": name, "params": params, "body": body, **notes}


def task(name, params, body, **notes):
    return {"kind": "task", "name": name, "params": params, "body": body, **notes}


def test(name, *do, given=()):
    return {"name": name, "given": list(given), "do": [list(d) for d in do]}


def laws(names, trace, says="counts"):
    """Laws that hold. `counts`: a world after each step; `tells`: each step logged its `at`; `still`: no time passed;
    `placed`: a B of the start is gone after its two days."""
    return [{"name": n, "trace": trace, "says": says} for n in names]


def call(name, *args):
    return ("call", name, list(args))


def start(name, *args):
    return ("start", name, list(args))


TELL = rule("tell", [], [["log", "now {now}"]])

CLOCK = {
    "name": "clock",
    "about": "The clock: `at` fires nothing, `advance` fires what falls due, its end included, in time order.",
    "decls": [
        TELL,
        rule("slow", [], [["log", "slow {now}"]], on=[["every", 15 * S]]),
        rule("beat", [], [["log", "beat {now}"], ["if", ["lt", ["now"], 40 * S], [], [["fail", "Late"]]]],
             on=[["every", 10 * S]]),
        rule("twice", [], [["log", "a {now}"], ["do", ["call", "tell", []]], ["log", "b {now}"]]),
    ],
    "tests": [
        test("starts_at_zero", call("tell"), call("twice")),
        test("the_end_is_included", ("advance", 10 * S - 1), ("advance", 1), call("tell"), ("advance", 0)),
        test("in_time_order_then_source_order", ("advance", 31 * S), call("tell")),
        test("at_fires_nothing", ("at", 25 * S), call("tell"), ("advance", 0), ("advance", 5 * S)),
        test("at_the_beginning", ("at", 0), call("tell")),
        test("at_goes_back", ("at", 25 * S), ("at", 5 * S), ("advance", 5 * S), call("tell")),
        test("a_refused_timer_goes_on", ("advance", 60 * S), call("tell")),
        test("a_child_goes_on_in_time", ("advance", 10 * S), given=[("test", "the_end_is_included")]),
        test("no_time_before_the_first", ("at", -1)),
        test("no_way_back_by_advance", ("advance", -1)),
    ],
    "laws": laws(["w1", "w2", "w3"], ["tell", "slow", "beat"])
    + laws(["only_traced_timers"], ["tell", "beat"])
    + laws(["at_is_now_1", "at_is_now_2"], ["tell"], "tells"),
}

STILL = {
    "name": "still",
    "about": "Nothing here asks for the time, so there is no clock: every step is at 0s.",
    "decls": [rule("add", [("n", R9)], [["log", "add {n}"]])],
    "tests": [test("a_line", call("add", 1))],
    "laws": laws(["no_time_passes"], ["add"], "still"),
}

STARTS = {
    "name": "starts",
    "about": "What leads to a start: not a private rule that only rules call, unless the law traces it.",
    "decls": [
        rule("write", [("n", R9)], [["log", "write {n}"]]),
        rule("add", [("n", R9)], [["log", "add {n}"], ["do", ["call", "write", [7]]]]),
        rule("up", [], [["do", ["call", "add", [1]]]], pub=True),
        rule("open", [("n", R9)], [["log", "open {n}"]], pub=True),
        rule("both", [], [["do", ["call", "open", [2]]], ["do", ["call", "add", [3]]]], pub=True),
        rule("lone", [("n", R9)], [["log", "lone {n}"]]),
    ],
    "tests": [test("one_calls_the_next", call("up"), call("both"), call("lone", 4))],
    "laws": laws(["s1", "s2", "s3", "s4"], ["up"])
    + laws(["traced_1", "traced_2", "traced_3", "traced_4"], ["up", "add"]),
}

OFTEN = {
    "name": "often",
    "about": "In a trace an advance ends when 100 things have fallen due in it, in a test it does not.",
    "decls": [
        rule("beat", [], [["if", ["lt", ["now"], 100 * S], [], [["log", "beat {now}"]]]], on=[["every", S]]),
        rule("seldom", [], [["log", "seldom {now}"]], on=[["every", 1000 * S]]),
    ],
    "tests": [test("a_test_goes_on", ("advance", 103 * S))],
    "laws": laws(["w1", "w2", "w3"], ["beat", "seldom"]) + laws(["one_of_them"], ["seldom"]),
}

TIMERS = {
    "name": "timers",
    "about": "In a trace the rule of a timer is a step when it changed a state, refused, or made something run.",
    "events": {"rang": ["n"], "lost": ["n"]},
    "decls": [
        rule("mark", [("n", ANY)], [["log", "mark {n}"]], on=[["event", "rang"]]),
        rule("loud", [], [["emit", "rang", [1]]], on=[["every", 2 * S]]),
        rule("unheard", [], [["emit", "lost", [1]]], on=[["every", 3 * S]]),
        task("sleeps", [("n", R3)], [["fail", "Never"]], retry=[{"tries": 3, "backoff": 100 * S}], key="n"),
        rule("starts", [], [["do", ["start", "sleeps", [1]]]], on=[["every", 5 * S]]),
    ],
    "tests": [test("in_a_test", ("advance", 6 * S))],
    "laws": laws(["loud_1", "loud_2"], ["loud"]) + laws(["unheard_1"], ["unheard"])
    + laws(["starts_1", "starts_2"], ["starts"]) + laws(["w1", "w2"], ["loud", "unheard", "starts"]),
}

TICKS = {
    "name": "ticks",
    "about": "`tick(rate)`: the k-th time is k seconds over the rate, rounded down, so it never drifts.",
    "decls": [
        TELL,
        rule("third", [], [["log", "third {now}"]], on=[["tick", 3]]),
        rule("many", [], [["if", ["lt", ["now"], 5 * S], [["log", "many {now}"]], []]], on=[["tick", 7]]),
    ],
    "tests": [
        test("thirds_of_a_second", ("advance", S), ("advance", S)),
        test("from_the_middle", ("at", 333_333_333), ("advance", 1), ("advance", 333_333_333), call("tell")),
        test("after_an_hour", ("at", 3600 * S), ("advance", S)),
    ],
    "laws": laws(["w1", "w2", "w3"], ["third", "many"]),
}

TIES = {
    "name": "ties",
    "about": "What falls due at one time goes in source order, a flow where it stands, a task's timer before its runs.",
    "flow": [{"from": "A", "to": "B", "after": 4 * S}, {"from": "B", "to": "C", "after": 4 * S}],
    # Before the declaration of this number, where it is not the last.
    "flow_at": 3,
    "decls": [
        rule("early", [], [["log", "early {now}"]], on=[["every", 4 * S]]),
        rule("mark", [], [["log", "mark {now}"]]),
        rule("give_up", [], [["log", "give up {now}"]]),
        task("job", [], [["do", ["call", "mark", []]], ["fail", "Never"]], on=[["every", 2 * S]],
             retry=[{"tries": 2, "backoff": 2 * S, "exhausted": "give_up"}]),
        rule("put", [("n", R3)], [["put", "n", "A"], ["log", "put {n}"]]),
        rule("late", [], [["log", "late {now}"]], on=[["every", 4 * S], ["every", 2 * S]]),
    ],
    "tests": [
        test("a_timer_before_a_run_that_sleeps", ("advance", 3 * S), ("advance", S)),
        test("a_deadline_between_the_rules", call("put", 2), call("put", 1), ("advance", 4 * S), ("advance", 4 * S)),
        test("what_is_overdue_sees_now", call("put", 1), ("advance", 2 * S), ("at", 7 * S), ("advance", S)),
        test("drain_ends_with_the_last_run", call("put", 1), ("advance", 2 * S), ("drain",)),
    ],
    "laws": laws(["w1", "w2", "w3"], ["put", "job", "early", "late"]),
}

EVENTS = {
    "name": "events",
    "about": "Events: delivered after the commit, each listener in a commit of its own, in order within one lane.",
    "events": {"placed": ["n", "by"], "noted": ["n"], "asked": ["n"]},
    "decls": [
        rule("place", [("n", R9)], [
            ["log", "place {n}"], ["emit", "placed", ["n", 7]], ["log", "placed {n}"], ["return", ["add", "n", 1]]]),
        rule("reserve", [("n", ANY)], [["log", "reserve {n}"], ["emit", "noted", ["n"]]], on=[["event", "placed"]]),
        rule("audit", [("by", ANY), ("n", ANY)], [
            ["log", "audit {n} by {by}"], ["if", ["eq", "n", 3], [["fail", "Unlucky"]], []]], on=[["event", "placed"]]),
        rule("write", [("n", ANY)], [["log", "write {n}"]], on=[["event", "noted"]]),
        rule("ask", [("n", R9)], [["emit", "asked", ["n"]], ["log", "ask {n}"], ["emit", "asked", ["n"]]]),
        rule("counted", [("n", ANY), ("more", ANY, ["add", "n", 5])], [["log", "counted {n} {more}"]],
             on=[["event", "asked"]]),
        rule("both", [("n", R9)], [
            ["emit", "placed", ["n", 1]], ["emit", "placed", [["add", "n", 1], 2]], ["emit", "noted", ["n"]]]),
        rule("refused", [("n", R9)], [["log", "never"], ["emit", "placed", ["n", 1]], ["fail", "No"]]),
        rule("handled", [("n", R9)], [
            ["let", "a", ["else", ["call", "place_or_fail", ["n"]], 0]], ["log", "got {a}"], ["emit", "noted", ["a"]]]),
        rule("place_or_fail", [("n", R9)], [
            ["let", "a", ["call", "place", ["n"]]], ["if", ["lt", "n", 5], [["fail", "Small"]], []], ["return", "a"]]),
    ],
    "tests": [
        test("after_the_commit", call("place", 1), call("place", 2)),
        test("in_order_within_a_lane", call("both", 1), call("both", 4), call("both", 6)),
        test("what_the_event_does_not_give", call("ask", 1), call("ask", 2)),
        test("a_refused_rule_emitted_nothing", call("refused", 1), call("place", 1)),
        test("a_handled_failure_takes_back_its_own", call("handled", 1), call("handled", 6)),
        test("a_listener_that_refuses_stops_nobody", call("place", 3), call("place", 4)),
        test("many", *[call("both", n) for n in (5, 2, 6, 0)]),
    ],
    "laws": laws(["w1", "w2", "w3", "w4", "w5", "w6"], ["place"])
    + laws(["o1", "o2", "o3", "o4"], ["both", "handled"])
    + laws(["heard"], ["place", "reserve", "write"])
    + laws(["defaults"], ["ask", "counted"]),
}

CHAINS = {
    "name": "chains",
    "about": "A test settles to the end; before a trace 100 things settle after each call, and what is left is gone.",
    "events": {"passed": ["n"]},
    "decls": [
        rule("begin", [("n", R9)], [["emit", "passed", ["n"]]]),
        rule("pass_on", [("n", ANY)], [
            ["if", ["lt", "n", 160], [["emit", "passed", [["add", "n", 1]]]], []], ["if", ["lt", "n", 158], [], [["log", "at {n}"]]]],
             on=[["event", "passed"]]),
    ],
    "tests": [test("to_the_end", call("begin", 0))],
    "laws": laws(["w1", "w2", "w3"], ["begin"]),
}

ACCESS = {
    "name": "access",
    "about": "`@access`: asked first, of every call; false or a failure inside gives its error, `NotFound` by default.",
    "decls": [
        rule("put", [("n", R9)], [["put", "n", "A"], ["log", "put {n}"]]),
        rule("plain", [("by", R9)], [["log", "plain {by}"], ["return", "by"]], access=[[["lt", "by", 5], None]]),
        rule("named", [("by", R9)], [["log", "named {by}"]],
             access=[[["lt", "by", 8], "Closed"], [["lt", 2, "by"], None]]),
        rule("row", [("n", R9)], [["log", "row {n}"]], access=[[["is", "n", "A"], None]]),
        rule("order", [("n", R9)], [["log", "order {n}"]],
             access=[[["lt", "n", 5], "Denied"]], guards=[[["lt", 7, "n"], "Low"], [["is", "n", "A"], "Gone"]]),
        rule("inner", [("n", R9)], [["let", "a", ["else", ["call", "plain", ["n"]], 9]], ["log", "inner {a}"]]),
        rule("through", [("n", R9)], [["log", "through {n}"], ["do", ["call", "plain", ["n"]]]]),
        rule("late", [("n", R9)], [["log", "late {n}"]], access=[[["lt", ["now"], 5 * S], "Late"]]),
    ],
    "tests": [
        test("denied_is_not_found", call("plain", 1), call("plain", 5)),
        test("the_first_clause_that_says_no", call("named", 8), call("named", 1), call("named", 5)),
        test("a_missing_row_is_a_no", call("row", 1), call("put", 1), call("row", 1)),
        test("before_the_guards", call("order", 6), call("order", 1)),
        test("a_rule_inside_is_asked_too", call("inner", 1), call("inner", 6), call("through", 2), call("through", 6)),
        test("it_reads_the_clock", call("late", 1), ("advance", 5 * S), call("late", 1)),
    ],
    "laws": laws(["w1", "w2"], ["plain", "named", "row", "order", "through", "put"]),
}

IDEMPOTENT = {
    "name": "idempotent",
    "about": "`@idempotent(key)`: the first reply under a key is kept with its arguments; a refusal is not.",
    "events": {"paid": ["n"]},
    "decls": [
        rule("pay", [("id", R3), ("n", R9)], [
            ["log", "pay {id} {n}"], ["emit", "paid", ["n"]], ["return", ["add", ["seen"], 0]]],
             key="id", access=[[["lt", "n", 9], None]], guards=[[["lt", ["seen"], 6], "Full"]]),
        rule("heard", [("n", ANY)], [["log", "heard {n}"]], on=[["event", "paid"]]),
        rule("never", [("id", R3)], [["log", "never"], ["if", ["lt", ["seen"], 3], [["fail", "Early"]], []]], key="id"),
        rule("around", [("id", R3), ("n", R9)], [
            ["let", "a", ["call", "pay", ["id", "n"]]], ["log", "around {a}"],
            ["if", ["eq", "n", 4], [["fail", "Four"]], []], ["return", "a"]]),
        rule("sum", [("a", R9), ("b", R9)], [["log", "sum {a} {b}"], ["return", ["add", "a", "b"]]], key=["add", "a", "b"]),
    ],
    "tests": [
        test("a_known_key_replays", call("pay", 1, 5), call("pay", 1, 5), call("pay", 2, 5)),
        test("other_arguments_are_refused", call("pay", 1, 5), call("pay", 1, 6), call("pay", 1, 5)),
        test("access_comes_first", call("pay", 1, 5), call("pay", 1, 9)),
        test("before_the_guards", call("pay", 1, 5), call("pay", 2, 5), call("pay", 3, 5), call("pay", 0, 5),
             call("pay", 1, 5)),
        test("a_refusal_is_not_kept", call("never", 1), call("pay", 1, 5), call("pay", 2, 5), call("never", 1),
             call("never", 1)),
        test("it_rolls_back_with_its_caller", call("around", 1, 4), call("pay", 1, 5), call("around", 1, 5)),
        test("the_payload_is_every_argument", call("sum", 1, 2), call("sum", 2, 1), call("sum", 1, 2)),
        test("a_child_knows_the_key", call("pay", 1, 5), given=[("test", "a_known_key_replays")]),
    ],
    "laws": laws(["w1", "w2", "w3"], ["pay", "never", "around", "sum"]),
}

DAY = 86400 * S
FLOWS = {
    "name": "flows",
    "about": "A flow: only its edges are moves of the field; an edge with `after` is taken by itself.",
    "flow": [
        {"from": "A", "to": "B", "via": "open"},
        {"from": "A", "to": "B", "via": "twice"},
        {"from": "B", "to": "B", "via": "again"},
        {"from": "B", "to": "C", "after": 2 * DAY},
        {"from": "A", "to": "C", "after": 7 * DAY},
        {"from": "A", "to": "C", "via": "close"},
        {"from": "B", "to": "A", "via": "whole"},
    ],
    "decls": [
        TELL,
        rule("put", [("n", R3)], [["put", "n", "A"], ["log", "put {n}"]]),
        rule("whole", [("n", R3)], [["put", "n", "A"], ["log", "whole {n}"]]),
        rule("appear", [("n", R3)], [["put", "n", "C"], ["log", "appear {n}"]]),
        rule("open", [("n", R3)], [["log", "open {n}"], ["move", "n", "B"]]),
        rule("again", [("n", R3)], [["move", "n", "B"], ["log", "again {n}"]]),
        rule("close", [("n", R3)], [["move", "n", "C"], ["log", "close {n}"]]),
        rule("remove", [("n", R3)], [["drop", "n"], ["log", "remove {n}"]]),
        rule("twice", [("n", R3)], [["move", "n", "B"], ["move", "n", "B"]]),
        rule("outer", [("n", R3)], [["do", ["call", "open", ["n"]]], ["log", "outer {n}"]]),
        rule("daily", [], [["log", "daily {now}"]], on=[["every", 2 * DAY]]),
    ],
    "tests": [
        test("an_edge_is_a_move", call("put", 1), call("open", 1), call("open", 1), call("close", 1)),
        test("a_missing_row", call("open", 1), call("remove", 1)),
        test("any_variant_may_appear", call("appear", 1), call("open", 1), call("remove", 1), call("put", 1)),
        test("a_whole_row_moves_where_it_differs", call("put", 1), call("put", 1), call("open", 1), call("put", 1),
             call("whole", 1)),
        test("a_self_move_needs_an_edge", call("put", 1), call("again", 1), call("twice", 1), call("open", 1),
             call("again", 1)),
        test("the_innermost_rule_moves", call("put", 1), call("outer", 1)),
        test("a_deadline", call("put", 1), call("open", 1), ("advance", 2 * DAY - 1), call("again", 1),
             ("advance", 2 * DAY - 1), ("advance", 1), call("tell")),
        test("a_deadline_loses_no_race", call("put", 1), ("advance", 6 * DAY), ("conflict", 5), ("advance", DAY),
             call("put", 2), call("put", 2)),
        test("a_move_voids_it", call("put", 1), ("advance", 6 * DAY), call("open", 1), ("advance", DAY),
             ("advance", DAY)),
        test("a_new_row_starts_anew", call("put", 1), ("advance", 6 * DAY), call("remove", 1), call("put", 1),
             ("advance", 6 * DAY), ("advance", DAY)),
        test("by_place_at_one_time", ("advance", 2 * DAY), ("advance", 7 * DAY), given=[("rows", {2: "B", 1: "B", 0: "A"})]),
        test("given_rows_begin_at_that_time", ("advance", 2 * DAY - 1), call("again", 1), ("advance", 2 * DAY),
             given=[("at", 3 * DAY), ("rows", {1: "B", 2: "B"})]),
        test("over_time", ("advance", DAY), ("at", 30 * DAY), call("tell"), ("advance", 0), call("tell"),
             given=[("at", 3 * DAY), ("rows", {1: "A"})]),
    ],
    "laws": laws(["w1", "w2", "w3", "w4"], ["put", "open", "again", "whole", "remove"])
    + laws(["the_first_rows_are_placed"], ["tell"], "placed"),
}

CHANCE = {
    "name": "chance",
    "about": "Fresh ids, numbers and tokens: each a function of the seed and of how many came before.",
    "decls": [
        rule("new", [], [["let", "a", ["id"]], ["let", "b", ["id"]], ["log", "id {a} {b}"]]),
        rule("roll", [], [["let", "a", ["int", 1, 6]], ["let", "b", ["int", -5, 5]], ["let", "c", ["int", 4, 4]],
                          ["log", "roll {a} {b} {c}"]]),
        rule("under", [], [["let", "a", ["under", 0, 2]], ["let", "b", ["under", 3, 4]], ["log", "under {a} {b}"]]),
        rule("secret", [], [["let", "a", ["token"]], ["log", "token {a}"]]),
        rule("wasted", [], [["let", "a", ["id"]], ["let", "b", ["int", 1, 6]], ["fail", "No"]]),
    ],
    "tests": [
        test("each_is_its_own", call("new"), call("new"), call("roll"), call("roll"), call("secret"), call("secret")),
        test("without_its_end", *[call("under") for _ in range(6)]),
        test("ids_and_words_are_apart", call("roll"), call("new"), call("secret")),
        test("a_refused_rule_drew_nothing", call("wasted"), call("new"), call("roll")),
        test("a_seed_is_for_words", ("seed", 7), call("roll"), call("new"), ("seed", 7), call("roll"), call("new")),
        test("a_child_goes_on", call("new"), call("roll"), given=[("test", "each_is_its_own")]),
        test("a_given_seed", call("roll"), call("new"), given=[("seed", 7)]),
        test("a_child_of_a_given_seed", call("roll"), given=[("test", "a_given_seed")]),
    ],
    "laws": laws(["w1", "w2"], ["new", "roll", "secret", "wasted"]),
}

FAULTS = {
    "name": "faults",
    "about": "`store.conflict(n)`: a commit that loses a race runs again; the fifth loss in a row is `Contended`.",
    "events": {"made": ["n"]},
    "decls": [
        rule("make", [("n", R9)], [["let", "a", ["id"]], ["log", "make {n} {a}"], ["emit", "made", ["n"]]]),
        rule("refuse", [("n", R9)], [["log", "never"], ["fail", "No"]]),
        rule("inner", [("n", R9)], [["log", "inner {n}"], ["do", ["call", "make", ["n"]]]]),
        rule("listen", [("n", ANY)], [["log", "listen {n}"]], on=[["event", "made"]]),
        rule("nothing", [], [["let", "a", ["int", 5, 4]], ["log", "never"]]),
        rule("nothing_under", [], [["let", "a", ["under", 3, 3]], ["log", "never"]]),
    ],
    "tests": [
        test("four_times_is_nothing", ("conflict", 4), call("make", 1), call("make", 2)),
        test("the_fifth_is_contended", ("conflict", 5), call("make", 1), call("make", 2)),
        test("conflicts_add_up", ("conflict", 2), ("conflict", 3), call("make", 1), call("make", 2)),
        test("a_refused_call_has_no_commit", ("conflict", 5), call("refuse", 1), call("make", 1)),
        test("one_commit_for_all_it_calls", ("conflict", 6), call("inner", 1), call("inner", 2)),
        test("a_delivery_commits_too", ("conflict", 8), call("make", 1), call("make", 2), ("conflict", 1),
             call("make", 3)),
        test("an_empty_range_stops_the_check", call("nothing")),
        test("so_does_one_without_its_end", call("nothing_under")),
    ],
}

TASKS = {
    "name": "tasks",
    "about": "Tasks: each step commits alone; a start is a part of its starter's commit; a key has one run.",
    "events": {"came": ["n"]},
    "decls": [
        TELL,
        rule("one", [("n", ANY)], [["log", "one {n}"], ["emit", "came", ["n"]], ["return", ["seen"]]]),
        rule("bad", [("n", ANY)], [["log", "never"], ["if", ["lt", "n", 0], [], [["fail", "Bad"]]], ["return", "n"]]),
        rule("small", [("n", ANY)], [["log", "small {n}"], ["if", ["lt", "n", 4], [], [["fail", "Large"]]]]),
        task("walk", [("n", R9)], [
            ["let", "a", ["call", "one", ["n"]]], ["look", "b"], ["let", "t", ["now"]],
            ["let", "c", ["call", "one", [["add", "n", 1]]]], ["do", ["call", "wrote", ["a", "b", "c", "t"]]],
            ["return", ["add", "a", "c"]]]),
        rule("wrote", [("a", ANY), ("b", ANY), ("c", ANY), ("t", ANY)], [["log", "wrote {a} {b} {c} {t}"]]),
        task("stops", [("n", R9)], [["do", ["call", "one", ["n"]]], ["do", ["call", "bad", ["n"]]], ["do", ["call", "small", [0]]]]),
        task("goes_on", [("n", R9)], [
            ["let", "a", ["else", ["call", "bad", ["n"]], 5]], ["do", ["call", "small", ["a"]]]]),
        task("fills", [("n", R9)], [["while", ["lt", ["seen"], "n"], [["do", ["call", "small", [1]]]]]]),
        task("once", [("k", R3), ("n", R9)], [["do", ["call", "small", ["n"]]], ["return", ["add", "k", "n"]]], key="k"),
        rule("starts", [("n", R9)], [["do", ["start", "walk", ["n"]]], ["log", "started {n}"]]),
        rule("starts_once", [("k", R3), ("n", R9)], [["log", "asked {k}"], ["do", ["start", "once", ["k", "n"]]]]),
        rule("starts_and_fails", [("n", R9)], [["do", ["start", "walk", ["n"]]], ["fail", "No"]]),
        task("nests", [("n", R9)], [["let", "a", ["call", "walk", ["n"]]], ["do", ["start", "once", [1, 2]]],
                                    ["do", ["call", "small", [2]]], ["return", "a"]]),
        task("nests_two", [("n", R3)], [["let", "a", ["call", "walk", ["n"]]],
                                        ["let", "b", ["call", "walk", [["add", "n", 3]]]], ["return", ["add", "a", "b"]]]),
        task("denied", [("n", R9)], [["do", ["call", "small", ["n"]]]], access=[[["lt", "n", 3], None]],
             guards=[[["lt", 1, "n"], "Few"]]),
        task("early", [("n", R9)], [["do", ["call", "small", [0]]], ["do", ["call", "small", [1]]]],
             guards=[[["lt", ["now"], 8 * S], "Late"]]),
        task("while_few", [("k", R3)], [["return", "k"]], key="k", access=[[["lt", ["seen"], 1], None]]),
        task("sums", [("k", R3), ("n", R9)], [["return", ["add", "k", "n"]]], key="k", access=[[["lt", "n", 5], None]]),
        task("reads_first", [("n", R9)], [
            ["let", "t", ["now"]], ["let", "i", ["int", 4, 4]], ["let", "a", ["else", ["call", "one", ["n"]], 5]],
            ["do", ["call", "wrote", ["a", "t", "i", "n"]]]]),
    ],
    "tests": [
        test("steps_commit_alone", call("walk", 1), call("stops", 1), call("goes_on", 1)),
        test("a_start_waits_for_the_commit", call("starts", 1), call("starts_and_fails", 1)),
        test("a_start_in_a_test", start("walk", 1), start("stops", 2)),
        test("it_reads_what_steps_wrote", call("fills", 3), call("fills", 3)),
        test("a_key_has_one_run", call("once", 1, 2), call("once", 1, 2), call("once", 1, 3), start("once", 1, 2),
             start("once", 1, 3)),
        test("a_reused_key_fails_the_starter", call("starts_once", 1, 2), call("starts_once", 1, 2),
             call("starts_once", 1, 3)),
        test("a_failed_run_may_start_again", call("once", 1, 5), call("once", 1, 5), start("once", 1, 5),
             call("once", 1, 2)),
        test("a_task_in_a_task", call("nests", 1)),
        test("two_tasks_in_a_task", call("nests_two", 1)),
        test("guards_of_a_task", call("denied", 3), call("denied", 1), call("denied", 2), start("denied", 1)),
        test("a_guard_reads_the_clock", call("early", 1), ("at", 8 * S), call("early", 1), start("early", 1)),
        test("the_time_of_a_step", ("at", 5), call("walk", 1)),
        test("access_before_the_key", call("sums", 1, 2), call("sums", 1, 9), call("sums", 1, 3),
             call("while_few", 1), call("while_few", 1), call("small", 1), call("while_few", 1)),
        test("access_at_a_start", start("denied", 3), start("denied", 1), start("sums", 1, 9), start("sums", 1, 2),
             start("sums", 1, 9), start("sums", 1, 3)),
        test("conflicts_hit_steps", ("conflict", 6), call("walk", 1), ("conflict", 5), call("goes_on", 1)),
        test("a_read_is_no_commit", ("conflict", 5), call("reads_first", 1)),
    ],
    "laws": laws(["w1", "w2", "w3", "w4"], ["walk", "stops", "tell"])
    + laws(["k1", "k2", "k3", "k4"], ["once", "starts_once", "fills"])
    + laws(["c1", "c2"], ["walk", "once", "crash"])
    + laws(["g1", "g2", "g3"], ["early", "crash"])
    + laws(["n1", "n2", "n3"], ["nests", "tell"]) + laws(["n4", "n5"], ["nests_two", "crash"]),
}

RETRY = {
    "name": "retry",
    "about": "`@retry`: a new attempt with an empty journal and the same key, after its backoff; then `exhausted`.",
    "events": {"order": ["n"]},
    "decls": [
        TELL,
        rule("mark", [("n", ANY)], [["log", "mark {n} {now}"], ["return", ["seen"]]]),
        rule("until", [("n", R9)], [["if", ["lt", ["seen"], "n"], [["fail", "Early"]], []], ["log", "enough {n}"]]),
        rule("give_up", [("n", R9)], [["log", "give up {n} {now}"]]),
        rule("order_it", [("n", R9)], [["emit", "order", ["n"]], ["emit", "order", ["n"]]]),
        task("tries", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]]],
             retry=[{"tries": 3, "on": "Early", "backoff": 2 * S, "exhausted": "give_up"}]),
        task("doubles", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["fail", "Never"]],
             retry=[{"tries": 5, "backoff": "exponential"}]),
        task("at_once", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]]],
             retry=[{"tries": 4}]),
        task("other", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]], ["fail", "Other"]],
             retry=[{"tries": 3, "on": "Early", "exhausted": "give_up"}]),
        task("two", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]], ["fail", "Late"]],
             retry=[{"tries": 2, "on": "Early", "backoff": S}, {"tries": 3, "on": "Late", "backoff": 3 * S}]),
        task("keyed", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]]], key="n",
             on=[["event", "order"]], retry=[{"tries": 2, "backoff": S, "exhausted": "give_up"}]),
        task("either", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]], ["fail", "Late"]],
             retry=[{"tries": 2, "on": "Early", "exhausted": "give_up"}, {"tries": 4, "backoff": S}]),
        rule("give_in", [("n", R9)], [["log", "give in {n} {now}"]]),
        task("each_its_own", [("n", R9)], [["do", ["call", "until", ["n"]]], ["fail", "Late"]],
             retry=[{"tries": 1, "on": "Early", "exhausted": "give_up"},
                    {"tries": 2, "on": "Late", "exhausted": "give_in"}]),
        task("idle", [("n", R9)], [["fail", "Never"]], retry=[{"tries": 2, "backoff": S, "exhausted": "give_up"}]),
        task("one_try", [("n", R9)], [["fail", "Never"]], retry=[{"tries": 1, "exhausted": "give_up"}]),
        rule("three", [("n", (0, 5))], [["do", ["start", "one_try", [x]]] for x in ("n", ["add", "n", 1], ["add", "n", 2])]),
        task("long", [("n", R9)], [["fail", "Never"]], retry=[{"tries": 14, "backoff": "exponential"}]),
        rule("minute", [], [["log", "minute"]], on=[["every", 60 * S]]),
    ],
    "tests": [
        test("until_it_passes", start("tries", 2), ("advance", 2 * S - 1), ("advance", 1), call("tell")),
        test("then_exhausted", start("tries", 9), ("drain",), call("tell"), ("dead",)),
        test("it_doubles", start("doubles", 1), ("drain",), ("dead",)),
        test("no_backoff_no_wait", start("at_once", 4), start("at_once", 9), ("dead",)),
        test("another_error_ends_it", start("other", 1), ("drain",), ("dead",)),
        test("two_clauses", start("two", 3), ("drain",), ("dead",)),
        test("a_direct_call_is_one_attempt", call("tries", 9), ("drain",), ("dead",)),
        test("one_run_for_two_deliveries", call("order_it", 9), ("drain",), ("dead",)),
        test("a_run_again_with_its_key", start("keyed", 7), ("drain",), start("keyed", 7), ("drain",), ("dead",),
             call("keyed", 7), ("dead",)),
        test("drain_fires_no_timer", start("doubles", 1), start("tries", 9), ("at", 59 * S), ("drain",),
             call("tell"), ("advance", 0), ("advance", 60 * S)),
        test("at_jumps_over_a_backoff", start("tries", 9), ("at", 10 * S), call("tell"), ("advance", 0), call("tell")),
        test("a_direct_call_is_an_attempt", start("keyed", 9), ("drain",), call("keyed", 9), ("dead",),
             start("keyed", 9), ("drain",), ("dead",)),
        test("the_first_clause_that_fits", start("either", 9), ("drain",), start("either", 0), ("drain",), ("dead",)),
        test("each_clause_has_its_end", start("each_its_own", 9), start("each_its_own", 0), ("dead",)),
        test("no_longer_than_an_hour", start("long", 1), ("drain",), ("dead",)),
        test("an_end_loses_no_race", start("idle", 1), ("conflict", 5), ("advance", S), call("tell")),
        test("each_end_is_a_commit", *[call("three", n) for n in (1, 2, 3, 4)]),
    ],
    "laws": laws(["w1", "w2", "w3"], ["tries", "mark"])
    + laws(["k1", "k2", "k3", "k8"], ["order_it", "two", "crash"]),
}

OUTSIDE = {
    "name": "outside",
    "about": "Calls to the outside: a step whose reply may be lost, though the call was made.",
    "decls": [
        rule("mark", [("n", ANY)], [["log", "mark {n}"]]),
        task("asks", [("n", R9)], [["do", ["send", "n"]], ["let", "a", ["ask", "n"]], ["do", ["call", "got", ["a"]]],
                                   ["return", "a"]]),
        rule("got", [("a", ANY)], [["log", "got {a}"]]),
        task("asks_twice", [("n", R9)], [["let", "a", ["else", ["ask", "n"], 0]], ["do", ["send", "n"]],
                                         ["do", ["call", "got", ["a"]]], ["do", ["send", ["add", "n", 1]]]]),
        task("insists", [("n", R9)], [["do", ["send", "n"]], ["let", "a", ["ask", "n"]], ["do", ["call", "got", ["a"]]]],
             retry=[{"tries": 3, "on": "Unreachable", "backoff": S}], key="n"),
        task("asks_surely", [("n", R9)], [["let", "a", ["sure", "n"]], ["do", ["call", "got", ["a"]]],
                                          ["let", "b", ["ask", "a"]], ["do", ["call", "got", ["b"]]]]),
        rule("jots", [("n", R9)], [["do", ["jot", "n"]], ["if", ["lt", "n", 5], [["fail", "Small"]], []]]),
        rule("jots_two", [("n", R9)], [["let", "a", ["else", ["call", "jots_well", ["n"]], 0]], ["do", ["jot", "a"]]]),
        rule("jots_well", [("n", R9)], [["do", ["call", "jots", ["n"]]], ["return", 1]]),
    ],
    "tests": [
        test("a_reply", call("asks", 1), ("sent",)),
        test("a_lost_reply", ("drop", 1, "reply"), call("asks", 1), ("sent",), call("asks", 1), ("sent",)),
        test("a_lost_request", ("drop", 1, "request"), call("asks", 1), ("sent",)),
        test("losses_add_up", ("drop", 1, "reply"), ("drop", 1, "reply"), call("asks", 1), call("asks", 2), ("sent",),
             ("duplicate", 2), ("duplicate", 1), call("asks", 3), call("asks", 4), call("asks", 5), ("sent",)),
        test("made_twice", ("duplicate", 1), call("asks", 1), ("sent",), call("asks", 2), ("sent",)),
        test("requests_before_replies", ("duplicate", 1), ("drop", 1, "reply"), ("drop", 1, "request"),
             call("asks_twice", 1), ("sent",), call("asks_twice", 3), ("sent",), call("asks_twice", 5), ("sent",)),
        test("again_after_a_loss", ("drop", 2, "reply"), start("insists", 1), ("drain",), ("sent",)),
        test("no_fault_is_for_a_call_that_names_no_failure", ("drop", 1, "request"), call("asks_surely", 1),
             ("duplicate", 1), call("asks_surely", 2)),
        test("what_a_rule_told_goes_with_it", call("jots", 1), ("sent",), call("jots", 7), ("sent",),
             call("jots_two", 2), call("jots_two", 8), ("sent",)),
        test("a_lost_race_told_nothing", ("conflict", 4), call("jots", 7), ("sent",), ("conflict", 5), call("jots", 8),
             ("sent",)),
        test("faults_go_on", call("asks", 1), ("sent",), call("asks", 2), ("sent",), given=[("test", "faults_left")]),
        test("faults_left", ("drop", 1, "reply"), call("mark", 1), call("jots", 7)),
    ],
    "laws": laws(["w1", "w2", "w3", "w4"], ["asks", "asks_twice"])
    + laws(["c1", "c2", "c3", "c4"], ["asks", "insists", "crash"])
    + laws(["s1", "s2", "s3", "s4"], ["asks_surely"]) + laws(["s5", "s6"], ["asks_surely", "crash"]),
}

BLOCKS = {
    "name": "blocks",
    "about": "`all` and `race`: branches step in a drawn order; the lowest index of those that failed, or passed, counts.",
    "decls": [
        rule("one", [("n", ANY)], [["log", "one {n}"], ["return", ["add", "n", 10]]], pub=True),
        rule("bad", [("n", ANY)], [["log", "never"], ["if", ["eq", "n", 1], [["fail", "First"]], []],
                                 ["if", ["lt", "n", 0], [], [["fail", "Second"]]], ["return", "n"]]),
        task("long", [("n", R9)], [["do", ["call", "one", ["n"]]], ["do", ["call", "one", [["add", "n", 1]]]],
                                   ["return", "n"]]),
        task("fails_late", [("n", R9)], [["do", ["call", "one", ["n"]]], ["fail", "LongOne"]]),
        task("no_step", [("n", R9)], [["fail", "NoStep"]]),
        task("nor_this", [("n", R9)], [["fail", "NorThis"]]),
        task("at_once", [("n", R9)], [["return", "n"]]),
        task("both_at_once", [("n", R9)], [["all", ["a", "b"], [["call", "no_step", ["n"]], ["call", "nor_this", ["n"]]]]]),
        task("none_at_once", [("n", R9)], [
            ["let", "a", ["race", [["call", "nor_this", ["n"]], ["call", "no_step", ["n"]]], None]]]),
        task("won_at_once", [("n", R9)], [
            ["let", "a", ["race", [["call", "at_once", [5]], ["call", "at_once", [6]]], None]],
            ["do", ["call", "got", ["a", "n"]]]]),
        rule("got", [("a", ANY), ("b", ANY)], [["log", "got {a} {b}"]]),
        task("both", [("n", R9)], [["all", ["a", "b"], [["call", "long", ["n"]], ["call", "one", [5]]]],
                                   ["do", ["call", "got", ["a", "b"]]]]),
        task("one_fails", [("n", R9)], [["all", ["a", "b"], [["call", "long", ["n"]], ["call", "bad", [2]]]]]),
        task("both_fail", [("n", R9)], [["all", ["a", "b"], [["call", "fails_late", ["n"]], ["call", "bad", [1]]]]]),
        task("fails_before_a_step", [("n", R9)], [["all", ["a", "b"], [["call", "long", ["n"]], ["call", "no_step", [1]]]]]),
        task("first", [("n", R9)], [["let", "a", ["race", [["call", "long", ["n"]], ["call", "long", [5]]], None]],
                                    ["do", ["call", "got", ["a", 0]]]]),
        task("one_left", [("n", R9)], [["let", "a", ["race", [["call", "bad", [1]], ["call", "long", ["n"]]], 5 * S]],
                                       ["do", ["call", "got", ["a", 1]]]]),
        task("all_lost", [("n", R9)], [["let", "a", ["race", [["call", "bad", [1]], ["call", "bad", [2]]], 5 * S]]]),
        task("no_time", [("n", R9)], [["let", "a", ["else", ["race", [["call", "long", ["n"]]], 0], 7]],
                                      ["do", ["call", "got", ["a", 2]]]]),
        task("nested", [("n", R9)], [
            ["all", ["a", "b"], [["call", "both", ["n"]], ["race", [["call", "long", [6]], ["call", "one", [8]]], None]]],
            ["do", ["call", "one", ["b"]]]]),
        task("in_turn", [("n", R9)], [
            ["all", ["a", "b"], [["call", "long", ["n"]], ["call", "one", [5]]]],
            ["all", ["c", "d"], [["call", "one", [7]], ["call", "long", ["b"]]]],
            ["do", ["call", "got", ["c", "d"]]]]),
        rule("small", [("n", (0, 1))], [["log", "small {n}"], ["return", "n"]]),
        task("stops", [("n", R9)], [["all", ["a", "b"], [["call", "long", ["n"]], ["call", "small", ["n"]]]]]),
    ],
    "tests": [test(f"runs_{name}", call(name, 1), call(name, 3)) for name in
              ("both", "one_fails", "both_fail", "fails_before_a_step", "both_at_once", "none_at_once", "won_at_once",
               "first", "one_left", "all_lost", "no_time", "nested", "in_turn")]
    + [test("a_branch_that_stops", call("stops", 1), call("stops", 2))]
    + [test(f"started_{i}", start("both", i), start("nested", i), start("first", i)) for i in range(4)],
    "laws": laws(["w1", "w2", "w3", "w4", "w5", "w6"], ["both", "one_left", "nested"])
    + laws(["c1", "c2"], ["both", "crash"]),
}

BUDGET = {
    "name": "budget",
    "about": "`@within` of a task: asked before each new step, of the time since the attempt began.",
    "decls": [
        rule("one", [("n", ANY)], [["log", "one {n} {now}"]], pub=True),
        *[task(name, [("n", R9)], [["do", ["call", "one", ["n"]]], ["do", ["call", "one", ["n"]]],
                                   ["do", ["call", "one", ["n"]]]], within=[S, over])
          for name, over in (("stops", "stop"), ("refuses", "refuse"))],
    ],
    "tests": [test("no_time_passes_in_a_test", call("stops", 1), call("refuses", 1))],
    "laws": laws(["w1", "w2", "w3", "w4"], ["stops", "refuses"]),
}

CALLED = {
    "name": "called",
    "about": "A task called by a task: with a key, tries or a budget that ends it, it has a run of its own, waited for.",
    "decls": [
        TELL,
        rule("mark", [("n", R9)], [["log", "mark {n} {now}"]]),
        rule("until", [("n", R9)], [["if", ["lt", ["seen"], "n"], [["fail", "Early"]], []], ["log", "enough {n}"]]),
        rule("give_up", [("n", R9)], [["log", "give up {n} {now}"]]),
        rule("got", [("a", ANY), ("b", ANY)], [["log", "got {a} {b} {now}"]]),
        rule("beat", [], [["log", "beat {now}"]], on=[["every", 3 * S]]),
        task("keyed", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]],
                                    ["return", ["add", "n", 10]]], key="n",
             retry=[{"tries": 3, "backoff": S, "exhausted": "give_up"}]),
        task("twice", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "until", ["n"]]]],
             retry=[{"tries": 2}]),
        task("steps", [("n", R9)], [["do", ["call", "mark", ["n"]]], ["do", ["call", "mark", ["n"]]], ["return", "n"]]),
        task("one_call", [("n", R9)], [["let", "a", ["call", "keyed", ["n"]]], ["do", ["call", "got", ["a", "n"]]]]),
        task("caught", [("n", R9)], [["let", "a", ["else", ["call", "keyed", ["n"]], 0]],
                                     ["do", ["call", "got", ["a", 1]]]]),
        task("through", [("n", R9)], [["do", ["call", "one_call", ["n"]]], ["do", ["call", "mark", ["n"]]]]),
        task("asks_twice", [("n", R9)], [["let", "a", ["call", "keyed", ["n"]]], ["let", "b", ["call", "keyed", ["n"]]],
                                         ["do", ["call", "got", ["a", "b"]]]]),
        task("no_key", [("n", R9)], [["do", ["call", "twice", ["n"]]], ["do", ["call", "twice", ["n"]]]]),
        task("both", [("n", R9)], [["all", ["a", "b"], [["call", "keyed", ["n"]], ["call", "keyed", [4]]]],
                                   ["do", ["call", "got", ["a", "b"]]]]),
        task("mixed", [("n", R9)], [["all", ["a", "b"], [["call", "keyed", ["n"]], ["call", "steps", [5]]]],
                                    ["do", ["call", "got", ["a", "b"]]]]),
        task("raced", [("n", R9)], [["let", "a", ["else", ["race", [["call", "keyed", ["n"]]], S + S // 2], 7]],
                                    ["do", ["call", "got", ["a", 2]]]]),
        task("either", [("n", R9)], [["let", "a", ["race", [["call", "keyed", ["n"]], ["call", "steps", [5]]], None]],
                                     ["do", ["call", "got", ["a", 3]]]]),
        task("again", [("n", R9)], [["let", "a", ["call", "keyed", ["n"]]], ["do", ["call", "got", ["a", 4]]],
                                    ["fail", "Late"]], retry=[{"tries": 2, "backoff": S}]),
        task("brief", [("n", R9)], [["let", "a", ["call", "keyed", ["n"]]], ["do", ["call", "mark", ["n"]]],
                                    ["return", "a"]], within=[S // 2, "refuse"]),
        task("patient", [("n", R9)], [["let", "a", ["else", ["call", "brief", ["n"]], 0]],
                                      ["do", ["call", "got", ["a", 5]]]]),
        task("there", [("n", R9)], [["do", ["call", "back", [["add", "n", 1]]]]], key="n"),
        task("back", [("n", R9)], [["do", ["call", "there", [["add", "n", -1]]]]], key="n"),
    ],
    "tests": [
        test("it_waits", start("one_call", 0), start("one_call", 6), ("advance", S), ("advance", S), call("tell")),
        test("a_call_lets_time_pass", call("one_call", 3), call("tell")),
        test("it_fails_as_the_run_does", call("one_call", 9), ("dead",), call("tell")),
        test("a_failure_is_caught", call("caught", 9), ("dead",)),
        test("in_a_task_without_a_run", call("through", 2), start("through", 9), ("drain",), ("dead",)),
        test("one_run_for_all", start("one_call", 5), start("one_call", 5), start("keyed", 5), start("caught", 5), ("drain",)),
        test("a_kept_reply", call("keyed", 0), call("one_call", 0), call("asks_twice", 0), call("asks_twice", 8), ("dead",)),
        test("without_a_key_a_run_each", call("no_key", 0), call("no_key", 9), ("dead",)),
        test("all_of_two", call("both", 1), call("both", 8), ("dead",)),
        test("beside_other_steps", call("mixed", 3), call("mixed", 9), ("dead",)),
        test("no_longer_than_the_timeout", call("raced", 9), call("tell"), ("drain",), ("dead",)),
        test("drain_stops_at_the_timeout", start("raced", 9), ("drain",), ("dead",)),
        test("who_loses_goes_on", call("either", 9), ("drain",), ("dead",)),
        test("the_next_attempt_asks_again", start("again", 0), ("drain",), ("dead",)),
        test("each_has_its_own_budget", call("patient", 0), call("patient", 7), call("tell")),
        test("a_start_can_lose", ("conflict", 5), call("one_call", 0), call("one_call", 0)),
        test("a_waiting_run_is_joined", start("keyed", 3), call("keyed", 3), call("keyed", 3), call("tell")),
        test("the_joined_run_fails", start("keyed", 9), call("keyed", 9), ("dead",), call("keyed", 9), ("dead",)),
        test("time_passes_for_all", start("keyed", 9), call("one_call", 9), call("tell"), ("dead",)),
        test("they_wait_for_each_other", call("there", 1)),
        test("also_when_started", start("back", 2)),
        *[test(f"started_{i}", start("both", i), start("mixed", 9 - i), start("caught", i), ("drain",), ("dead",))
          for i in range(5)],
    ],
    "laws": laws(["w1", "w2", "w3", "w4"], ["one_call", "both", "mixed"])
    + laws(["c1", "c2", "c3", "c4"], ["one_call", "raced", "either", "crash"])
    + laws(["b1", "b2"], ["patient", "again", "keyed"])
    + laws(["n1", "n2"], ["no_key", "crash"]),
}


def compared(prog, times=1):
    """The same program without its tests, and with its laws over two traces of one world, each so many times."""
    both = [{**law, "name": f"two_{law['name']}{'abcd'[i]}", "says": "counts", "beside": True}
            for law in prog["laws"] for i in range(times)]
    about = f"The declarations of `{prog['name']}`, and laws that compare two traces of one world."
    return {**prog, "name": f"{prog['name']}_twice", "about": about, "tests": [], "laws": both}


PROGRAMS = [CLOCK, STILL, STARTS, OFTEN, TIMERS, TICKS, TIES, EVENTS, CHAINS, ACCESS, IDEMPOTENT, FLOWS, CHANCE, FAULTS, TASKS, RETRY, OUTSIDE, BLOCKS, BUDGET,
            compared(CHANCE, 4)]
# What not every printer prints.
AHEAD = [CALLED, *map(compared, [EVENTS, TIMERS, FLOWS, RETRY, OUTSIDE, CALLED])]
