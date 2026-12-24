//! Atomic places: where a plain value goes in and out of one, what a step on one is, and what has no form.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_lir::eval::{self, Config, Status};
use spec_lang_lir::node::{ExprKind, StmtKind};
use spec_lang_lir::{Lir, Prim, walk};
use spec_lang_types::Checked;

fn program(src: &str) -> Checked {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
}

fn lowered(src: &str) -> Lir {
    spec_lang_lir::lower(&program(src)).unwrap_or_else(|ds| panic!("{ds:?}"))
}

fn refused(src: &str) -> Vec<String> {
    let found = spec_lang_lir::lower(&program(src)).unwrap_err();
    assert!(found.iter().all(|d| d.code == "E-UNSUPPORTED"), "{found:?}");
    found.into_iter().map(|d| d.message).collect()
}

const COUNTER: &str = "
type Counter(n: Atomic[u8] = 250, on: Atomic[Bool] = true);
state all: Map[1..=3, Counter] = Map(1 -> Counter(), 2 -> Counter(n: 1));

rule hit(i: 1..=3, by: u8) -> u8 = machine { return all[i].n.fetch_add(by, relaxed); }
rule twice(i: 1..=3) = machine { all[i].n.fetch_add(3, acquire); all[i].n.fetch_add(3, release); }
rule swap(i: 1..=3, old: u8, new: u8) = machine { all[i].n.replace_if(old, new: new, o: seq); }

test goes_round = {
  hit(1, by: 10) -> 250;
  hit(1, by: 0) -> 4;
  twice(1);
  assert all[1].n == 10 and all[1].on and all[2] == Counter(n: 1, on: true);
}
test changes_what_is_there = {
  swap(2, old: 1, new: 9);
  swap(2, old: 1, new: 7) -> fail Changed;
  swap(3, old: 1, new: 7) -> fail Missing;
  assert all[2].n == 9 and all.size == 2;
}
law no_other_place(t: Trace[hit | twice | swap], i: 1..=3) =
  t.steps.all(s => s.event.is(hit(i, by: _)) or s.event.is(twice(i)) or s.event.is(swap(i, _, _)) or
    s.before.all.get(i) == s.after.all.get(i));
";

#[test]
fn a_step_on_a_place_is_one_change_of_it() {
    let l = lowered(COUNTER);
    for c in eval::run_all(&l, Config { jobs: 1, ..Config::default() }) {
        assert_eq!(c.status, Status::Pass, "{}: {:?}", c.name, c.diag);
    }
    let body = |name: &str| l.rules.iter().find(|r| r.info.name == name).unwrap().body.expr().unwrap();
    let steps = |name: &str| {
        let mut out = Vec::new();
        walk::stmts(body(name), &mut |s| {
            if let StmtKind::Mutate { op, args, was, .. } = &s.kind {
                let Some(ExprKind::Text(order)) = args.last().map(|x| &x.kind) else { panic!("{args:?}") };
                out.push((*op, order.clone(), was.is_some()));
            }
        });
        out
    };
    // What was there has a name only where somebody asks for it.
    assert_eq!(steps("hit"), [(Prim::AtomicAdd, "relaxed".to_string(), true)]);
    let twice = ["acquire", "release"].map(|order| (Prim::AtomicAdd, order.to_string(), false));
    assert_eq!(steps("twice"), twice);
    assert_eq!(steps("swap"), [(Prim::AtomicReplaceIf, "seq".to_string(), false)]);
}

#[test]
fn an_atomic_place_is_a_state_or_a_field() {
    let step = "rule go() = machine { a.n.store(1, seq); }";
    for (src, what) in [
        ("state a: Array[Atomic[u8], 2];".to_string(), "the type `Array[Atomic[u8], 2]`"),
        (
            format!(
                "type A(n: Atomic[u8] = 0);\nstate a: A = A();\n{step}\nlaw one(t: Trace[go]) = t.states.all(s => s.a.is(A(0)));"
            ),
            "a pattern over an `Atomic`",
        ),
    ] {
        let said = refused(&src);
        assert!(said.iter().any(|d| d.contains(what)), "{src}: {said:?}");
    }
}
