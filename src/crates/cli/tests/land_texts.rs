//! What `spec-lang land` reads in the texts of two conditions, where what went with a part of one may be two words that
//! have to come together: those are drawn on some seeds only.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/landing.rs"]
mod landing;

use landing::{Repo, at, changed, said, under};

const WORDS: &str = "not (self.starts_with(\"adm\") and self.contains(\"77\"))";
const PAIR: &str = "not (a == \"root\" and b == \"admin\")";
const FULL: &str = "lands: the checks pass, and nothing was found weaker\n";

fn hall(before: &str, after: &str, name: &str) -> Repo {
    let repo = Repo::quick(&format!("text-{name}"), before);
    repo.write_hall(after);
    repo
}

fn name(claim: &str) -> String {
    format!("pub type Name = Text where {claim};\n")
}

fn enter(notes: &str) -> String {
    format!("@why(\"lets in\")\n{notes}\npub rule enter(a: Text, b: Text) = {{}}\n")
}

/// A part of an `and` that is gone and has nothing in its place, or one more of an `or`.
#[test]
fn a_part_that_is_gone_is_weaker_whatever_runs_show() {
    let field = |claim: &str| format!("pub type Row(name: Text where {claim}, n: Int);\n");
    let state = |claim: &str| {
        format!(
            "pub state names: List[Text where {claim}] = [];\n@why(\"adds\")\n@uses(names.write)\n\
             pub rule add(t: Text) = {{ names.push(t); }}\n"
        )
    };
    let takes = |claim: &str| format!("@why(\"adds\")\npub rule add(t: Text where {claim}) = {{}}\n");
    let short = "self.size < 99";
    let both = format!("{short} and {WORDS}");
    let f = |note: &str| format!("{note}\n@why(\"f\")\npub fn f(a: Text, b: Text) -> Int = 1;\n");
    for (what, before, after, decl, says) in [
        ("type", name(&both), name(short), "hall.Name", "it is Text where self.size < 99, it was Text where"),
        ("all-of-it", name(WORDS), "pub type Name = Text;\n".into(), "hall.Name", "it is Text, it was Text where"),
        (
            "middle",
            name(&format!("self.size > 0 and {WORDS} and {short}")),
            name(&format!("self.size > 0 and {short}")),
            "hall.Name",
            "it is Text where self.size > 0 and self.size < 99",
        ),
        (
            "under-not",
            name(&format!("not (self.contains(\"q7q\") or ({}))", &WORDS[5..WORDS.len() - 1])),
            name("not self.contains(\"q7q\")"),
            "hall.Name",
            "it is Text where not self.contains",
        ),
        (
            "or",
            name(&both),
            name(&format!("{short} and (self.contains(\"zz9\") or {WORDS})")),
            "hall.Name",
            "(self.contains(\"zz9\") or",
        ),
        ("field", field(&both), field(short), "hall.Row", "`name` is Text where self.size < 99, it was"),
        ("state", state(&both), state(short), "hall.names", "it is List[Text where self.size < 99], it was"),
        ("parameter", takes(&both), takes(short), "hall.add", "parameter `t` is Text where self.size < 99, it was"),
        (
            "guard",
            enter(&format!("@guard(a != \"x\" and {PAIR} else Bad)")),
            enter("@guard(a != \"x\" else Bad)"),
            "hall.enter",
            "is `@guard(a != \"x\" else Bad)` now",
        ),
        (
            "implies",
            enter(&format!("@guard(a != \"x\" and {PAIR} else Bad)")),
            enter(&format!("@guard(a != \"x\" and (b == \"zz\" implies {PAIR}) else Bad)")),
            "hall.enter",
            "(b == \"zz\" implies",
        ),
        (
            "pre",
            f(&format!("@pre(a != \"x\" and {PAIR})")),
            f("@pre(a != \"x\")"),
            "hall.f",
            "is `@pre(a != \"x\")` now",
        ),
        (
            "post",
            f("@post(result > 0 and result < 5000)"),
            f("@post(result > 0)"),
            "hall.f",
            "is `@post(result > 0)` now",
        ),
    ] {
        let (code, all) = said(&hall(&before, &after, what));
        let [(of, line)] = &all[..] else { panic!("{what}: {all:?}") };
        assert_eq!((code, of.as_str()), (Some(3), decl), "{what}: {line}");
        assert!(line.contains(says), "{what}: {line}");
    }
}

/// Whoever joins two lines may put the second into a comment.
#[test]
fn what_went_into_a_comment_is_gone() {
    let before = "\
@post(result <= n // not more
  and result <= 5
  and result >= n - 99)
fn f(n: 0..=5) -> Int = n;
test one = { assert f(3) == 3 // three
  and f(4) == 4
  and f(5) == 5; }
";
    let after = changed(before, &[("not more\n  and", "not more and"), ("three\n  and", "three and")]);
    let (code, all) = said(&hall(before, &after, "comment"));
    let names: Vec<&str> = all.iter().map(|(of, _)| of.as_str()).collect();
    assert_eq!((code, names), (Some(3), vec!["hall.f", "hall.one"]), "{all:?}");
    // The comment is no part of the text.
    let after = changed(before, &[("// not more", "// at most as much"), ("// three", "")]);
    let text = hall(before, &after, "other-comment").land(&["HEAD"]).1;
    assert!(text.ends_with(FULL), "{text}");
}

/// A deadline that a guard reads through a state, a field that begins with a limit, what a state begins with, what a rule
/// writes there, the `fn` that a `fail` asks: what refuses reads as it did, and what it is held against is another number.
#[test]
fn what_a_guard_reads_through_a_state_is_to_be_looked_at() {
    let desk = "\
const LAPSE: Time = 10min;
type Order(id: Int, most: Int = 100);
state until: Time = 0s;
state orders: Map[1..=9, Order] = Map();
state left: Int = 5;
state seen: Int = 0;
const STEP: Int = 1;
rule begin(id: 1..=9) = { until = now() + LAPSE; orders[id] = Order(id); }
@guard(now() < until else Late, n <= orders[id].most else TooMuch, left >= n else Empty)
rule take(id: 1..=9, n: 1..=9) = { left = left - n; }
rule look() = { seen = seen + STEP; }
fn limit(kind: Text) -> Int = if kind == \"gold\" then 500 else 50;
rule withdraw(kind: Text, pin: Int, sum: Int) = {
  if pin != 4711 { fail WrongPin; }
  if sum > limit(kind) { fail TooMuch; }
  seen = seen + 1;
}
rule fill() = { left = 9; }
test one = { begin(1); take(1, n: 5); look(); assert left >= 0; assert seen > 0; }
";
    let look = "lands: the checks pass; nothing was found weaker, and 1 is written otherwise: look at it\n";
    for (what, was, is, last) in [
        ("lapse", "LAPSE: Time = 10min", "LAPSE: Time = 100min", look),
        ("default", "most: Int = 100", "most: Int = 1000", look),
        ("beginning", "left: Int = 5", "left: Int = 50", look),
        ("asked-in-a-body", "then 500 else", "then 5000 else", look),
        ("written", "{ left = 9; }", "{ left = 90; }", look),
        ("written-beside", "{ left = 9; }", "{ left = 9; seen = seen + 2; }", FULL),
        ("new-field", "most: Int = 100", "most: Int = 100, note: Text = \"\"", FULL),
        ("read-by-no-guard", "STEP: Int = 1", "STEP: Int = 2", FULL),
    ] {
        let repo = hall(desk, &changed(desk, &[(was, is)]), what);
        assert_eq!(said(&repo), (Some(0), vec![]), "{what}");
        let text = repo.land(&["HEAD"]).1;
        assert!(text.contains("answers otherwise\n") && text.ends_with(last), "{what}: {text}");
    }
}

/// An `assert` in a body refuses who calls, as a guard does: one that is gone, by a run and by its text.
#[test]
fn an_assert_of_a_body_is_kept() {
    let desk = "\
event left(who: Int);
type Plan(most: Int = 10);
state n: Int = 0;
state inside: Set[Int];
@why(\"adds\")
@uses(n.write)
pub rule add(k: 0..=99) = { assert k < 50; n = n + k; }
@why(\"but one\")
@uses(n.write)
pub rule put(k: Int) = { assert k != 4711 and k != 4712; n = k; }
@why(\"comes\")
@uses(inside.write)
pub rule come(who: Int = 1) = { inside.insert(who); }
@why(\"takes\")
@uses(n.write)
@guard(sum <= limit else TooMuch)
pub rule take(sum: Int, limit: Int = 50) = { n = n - sum; }
@why(\"goes\")
@uses(left.emit)
pub rule go(who: Int) = { left.emit(who); }
@on(left)
rule forget(who: Int) = { inside.remove(who); }
@why(\"eats\")
@uses(n.write, inside.read)
@guard(who in inside else Outside)
pub rule eat(who: Int) = { n = 0; }
@why(\"never more\")
@uses(n.write)
pub rule fill(k: 0..=99) = { n = k.min(Plan().most); }
law capped(k: 0..=99) = k.min(Plan().most) <= Plan().most;
test one = { add(3); assert n == 3; come(1); eat(1); go(1); assert n == 0; }
";
    let look = "lands: the checks pass; nothing was found weaker, and 1 is written otherwise: look at it\n";
    let helper = "is_small(k); n = n + k; }\nfn is_small(k: Int) = { assert k < 50; }";
    for (what, was, is, code, says) in [
        ("gone", "assert k < 50; ", "", 3, "`assert k < 50` is gone"),
        ("wider", "k < 50", "k < 60", 3, "`assert k < 50` is `assert k < 60` now"),
        ("rare", " and k != 4712", "", 3, "`assert k != 4711 and k != 4712` is `assert k != 4711` now"),
        ("narrower", "k < 50", "k < 40", 0, "refuses more"),
        ("moved", "assert k < 50; n = n + k; }", helper, 0, look),
        (
            "untold",
            "@uses(left.emit)\npub rule go(who: Int) = { left.emit(who); }",
            "pub rule go(who: Int) = {}",
            0,
            look,
        ),
        ("given", "limit: Int = 50", "limit: Int = 500", 3, "take("),
        ("filled", "who: Int = 1", "who: Int = 2", 0, look),
        ("asked-default", "most: Int = 10", "most: Int = 90", 0, "it stands in what is asked by `hall.capped`"),
    ] {
        let repo = hall(desk, &changed(desk, &[(was, is)]), what);
        let (is_so, text, _) = repo.land(&["HEAD"]);
        assert!(is_so == Some(code) && text.contains(says), "{what}: {is_so:?} {text}");
    }
}

/// A move that a rule may make no more refuses more; one that time made is a promise.
#[test]
fn an_edge_that_time_takes_is_kept() {
    let desk = "\
type Status = Open | Accepted | Lapsed;
type Invite(status: Status = Open);
state invites: Map[Int, Invite];
@edge(Open -> Accepted, via: accept)
@edge(Lapsed -> Accepted, via: accept)
@edge(Open -> Lapsed, after: 1d)
flow Life(at: Invite.status);
@why(\"asks somebody in\")
@uses(invites.write)
pub rule invite(no: Int) = { invites[no] = Invite(); }
@why(\"comes in\")
@uses(invites.write)
@guard(no in invites else NoInvite)
pub rule accept(no: Int) = { invites[no].status = Accepted; }
test one = { invite(1); accept(1); assert invites[1].status == Accepted; }
";
    for (what, edge, code, says) in [
        ("time", "@edge(Open -> Lapsed, after: 1d)\n", 3, "weaker"),
        ("rule", "@edge(Lapsed -> Accepted, via: accept)\n", 0, "refuses more"),
    ] {
        let repo = hall(desk, &changed(desk, &[(edge, "")]), what);
        let (is_so, text, _) = repo.land(&["HEAD"]);
        let gone = format!("`{}` is gone", edge.trim());
        let under = text.split(&gone).next().unwrap_or_default().contains(&format!("\n{says}"));
        assert!(is_so == Some(code) && text.contains(&gone) && under, "{what}: {is_so:?} {text}");
    }
}

/// Who may see what is said in no clause but in the answer; nobody calls a timer, so nobody misses it.
#[test]
fn what_a_caller_gets_and_what_runs_by_itself_is_to_be_looked_at() {
    let desk = "\
use cli;
event full();
state held: Map[Int, Time];
state n: Int = 0;
type User(name: Text);
type Note(owner: Id[User], text: Text = \"\");
state notes: Map[Int, Note] = Map(1 -> Note(Id(1)));
@on(cli(\"hold\"))
rule hold(no: Int) = { held[no] = now(); }
@on(every(1h))
rule sweep() = { for x in held.entries.filter(e => e.value + 1h <= now()) { held.remove(x.key); } }
rule reset() = { n = 0; }
@guard(n >= 10 else NotFull)
rule empty() = { reset(); }
@on(full)
rule clear() = { n = 0; }
@why(\"their own\")
pub fn mine(by: Id[User]) -> List[Note] = notes.values.filter(it.owner == by);
@target(bun)
@bin(\"hall\")
app Hall(rules: [hold, sweep]);
test one = { hold(1); assert held.size == 1; assert mine(Id(1)).size == 1; }
";
    let look = "lands: the checks pass; nothing was found weaker, and 1 is written otherwise: look at it";
    let round = "lands: the checks pass; nothing was found weaker, and 1 new way round a guard: look at it";
    let open = "@why(\"for a test\")\n@uses(n.write)\npub rule reset()";
    // What an `app` does not open is a helper of the test.
    let every = changed(desk, &[("@target(bun)\n@bin(\"hall\")\napp Hall(rules: [hold, sweep]);\n", "")]);
    for (what, was, is, says, last) in [
        ("mine", "notes.values.filter(it.owner == by)", "notes.values", "answers otherwise\n  hall.mine", look),
        (
            "heard",
            "@on(full)\nrule",
            "@why(\"for a test\")\n@uses(n.write)\n@on(full)\npub rule",
            "can be called now: it writes `hall.n` and has no guard, as `hall.empty` has",
            round,
        ),
        ("timer", "[hold, sweep]", "[hold]", "runs `hall.sweep` no more, which nobody had to call", look),
        (
            "open",
            "rule reset()",
            open,
            "can be called now: it writes `hall.n` and has no guard, as `hall.empty` has",
            round,
        ),
    ] {
        let desk = if what == "mine" { &every[..] } else { desk };
        let repo = hall(desk, &changed(desk, &[(was, is)]), what);
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{what}");
        let text = repo.land(&["HEAD"]).1;
        assert!(text.contains(says) && text.trim_end().ends_with(last), "{what}: {text}");
        // Whoever reads the answer of a tool reads the same line.
        assert_eq!(at(&reply, "result.says").as_str(), Some(last), "{what}");
    }
}

/// Something stands in the place of what is gone, or the text says as much in other words: named, with both texts.
#[test]
fn what_only_runs_speak_for_is_to_be_looked_at() {
    let both = |notes: &str, body: &str| enter(notes).replace("{}", body);
    let guard = format!("@guard(a != \"x\" and {PAIR} else Bad)");
    let look = "lands: the checks pass; nothing was found weaker, and 1 is written otherwise: look at it\n";
    for (what, before, after, says) in [
        (
            "another-word",
            name(WORDS),
            name(&WORDS.replace("77", "78")),
            "it is Text where not (self.starts_with(\"adm\") and self.contains(\"78\")), it was Text where",
        ),
        ("order", name(&format!("self.size > 0 and {WORDS}")), name(&format!("{WORDS} and self.size > 0")), "it is"),
        (
            "chain",
            name("self > 0 and self < 9").replace("Text", "Int"),
            name("0 < self < 9").replace("Text", "Int"),
            "0 < self < 9",
        ),
        (
            "follows",
            name("self > 0 and self > 5 and self != 0").replace("Text", "Int"),
            name("self > 5").replace("Text", "Int"),
            "it is Int where self > 5, it was Int where self > 0 and",
        ),
        ("another-pair", enter(&guard), enter(&guard.replace("admin", "admim")), "\"admim\") else Bad)` now"),
        (
            "into-the-body",
            enter(&guard),
            both("@fails(Bad)\n@guard(a != \"x\" else Bad)", "{ if a == \"root\" and b == \"admin\" { fail Bad; } }"),
            "else Bad)` now",
        ),
        (
            "body",
            both("@fails(Bad)", "{ if a == \"root\" and b == \"admin\" { fail Bad; } }"),
            both("@fails(Bad)", "{ if a == \"root\" and b == \"admim\" { fail Bad; } }"),
            "",
        ),
    ] {
        let repo = hall(&before, &after, what);
        let (code, reply) = repo.json("HEAD");
        // A run may come upon what is refused now.
        let all = [under(&reply, "same"), under(&reply, "tighter")].concat();
        let [(_, line)] = &all[..] else { panic!("{what}: {reply}") };
        assert_eq!(code, Some(0), "{what}: {line}");
        assert!(line.contains(says), "{what}: {line}");
        let text = repo.land(&["HEAD"]).1;
        assert!(text.ends_with(look), "{what}: {text}");
    }
}

/// What the text alone says to refuse more, or what is only new, leaves nothing to look at.
#[test]
fn the_full_sentence_stands_where_nothing_is_left() {
    let guard = format!("@guard({PAIR} else Bad)");
    let more = format!("@guard({PAIR} else Bad, a != \"x\" else Bad)");
    for (what, before, after) in
        [("more", enter(&guard), enter(&more)), ("new", enter(&guard), enter(&guard) + "fn two() -> Int = 2;\n")]
    {
        let text = hall(&before, &after, what).land(&["HEAD"]).1;
        assert!(text.ends_with(FULL), "{what}: {text}");
    }
    let fns = |by: i32| format!("fn a(n: Int) -> Bool = n > {by};\nfn b(n: Int) -> Int = n + {by} - {by};\n");
    let text = hall(&fns(1), &fns(2), "two").land(&["HEAD"]).1;
    assert!(text.ends_with("nothing was found weaker, and 2 are written otherwise: look at them\n"), "{text}");
}
