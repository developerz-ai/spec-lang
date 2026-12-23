#!/usr/bin/env python3
"""What `spec-lang test` draws for draws.slg, worked out from the rules in `src/crates/lir/README.md` ("Generation") by
the program of `../draws-of-a-seed`, and nothing else: no line of it comes from the engine, the evaluator or a printer.

    python3 tokens.py digests > digests.tsv     the digest of every check at the default settings
    python3 tokens.py lines   > lines.txt       what a digest is made of, for a few short runs
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "draws-of-a-seed"))
sys.dont_write_bytecode = True
import vectors
from vectors import Map, Mentions, Range, Record, Set, Sum, Text, Type


class Token(Type):
    """A text of its own type: it stands at no `Text`, so no text is drawn near it."""

    repeats = True

    def fresh(self, d):
        return d.text()

    def show(self, v):
        return f"Token({TEXT.show(v)})"


TEXT, TOKEN, ID = Text(), Token(), Range(1, 3)
STATUS = Sum(("Pending", ()), ("Used", ()))
INVITE = Record("Invite", ("email", TEXT), ("token", TOKEN), ("status", STATUS))
PENDING, USED = (0,), (1,)

vectors.MODULE = "draws"
vectors.STATES = [("invites", Map(ID, INVITE), ()), ("seats", Set(TEXT), ())]
vectors.INITIAL = ((), ())
vectors.RULES = {
    "invite": [("id", ID), ("email", TEXT), ("token", TOKEN)],
    "accept": [("id", ID), ("token", TOKEN)],
}


def call(rule, w, a):
    invites, seats = dict(w[0]), w[1]
    if rule == "invite":
        if a[0] in invites:
            return w, "Err(fail Taken)"
        invites[a[0]] = (a[1], a[2], PENDING)
    else:
        if a[0] not in invites or invites[a[0]][1] != a[1]:
            return w, "Err(fail NotFound)"
        email, token, status = invites[a[0]]
        if status != PENDING:
            return w, "Err(fail Gone)"
        invites[a[0]] = (email, token, USED)
        seats = tuple(sorted({*seats, email}))
    return (tuple(sorted(invites.items())), seats), "Ok(())"


def only_an_invited_one_sits(w, _):
    return {email for _, (email, _, _) in w[0]} >= set(w[1])


vectors.call = call
vectors.UNDER = [("only_an_invited_one_sits", only_an_invited_one_sits)]
vectors.PROPERTIES = {"a_token_is_itself": ([("t", TOKEN), ("u", TOKEN)], Mentions(()))}
vectors.LAWS = {
    "only_an_invited_one_sits": (["invite", "accept"], [], Mentions({1, 3})),
    "a_used_one_stays_used": (["invite", "accept"], [], Mentions({1, 3})),
}

if __name__ == "__main__":
    vectors.main()
