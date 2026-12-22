//! What checks may take together does not hang on what is known of them: a kept pass counts the steps it took.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Runs, Store};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{Allowance, Check, Config, Status, Took, checks};
use spec_lang_types::Checked;
use std::path::Path;

/// `far` starts where `near` ends, and that where `first` does; `alone` is as long as all of them.
const PROGRAM: &str = "state k: Int = 0;
rule up(by: Int) = { var i = 0; while i < by { i = i + 1; } k = k + i; }
test first = { up(50); assert k == 50; }
@given(first)
test near = { up(5); assert k == 55; }
@given(near)
test far = { up(5); assert k == 60; }
test alone = { up(70); assert k == 70; }
";

const ALL: [&str; 4] = ["first", "near", "far", "alone"];

struct Place {
    program: Checked,
    index: Index,
    store: Store,
}

impl Place {
    fn new(name: &str) -> Place {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("counted-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        let p = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap();
        let program = spec_lang_check::check(p).unwrap();
        let index = Index::of(&program.prog, &Moves::default());
        Place { program, index, store: Store::On(Cache::at(&dir)).trials() }
    }

    fn check(&self, name: &str) -> Check {
        let p = &self.program.prog;
        checks(p).into_iter().find(|c| c.name(p) == format!("m.{name}")).unwrap()
    }

    /// These checks in this order: how each ended, what it took and how many were known; then what all of them took.
    fn run(&self, names: &[&str], store: &Store, together: u64) -> (Vec<(Status, Took)>, u32, [u64; 2]) {
        let allowed = Allowance { together, ..Allowance::default() };
        let config = Config { jobs: 1, ..Config::default() };
        let mut runs = Runs::allowed(&self.program, &self.index, config, store, allowed);
        let each = names.iter().map(|n| runs.check(self.check(n))).map(|c| (c.status, c.took)).collect();
        (each, runs.cost.cached, [runs.steps(), runs.longest()])
    }
}

#[test]
fn a_known_pass_counts_what_it_took() {
    let place = Place::new("known");
    let (fresh, _, took) = place.run(&ALL, &Store::Off, u64::MAX);
    assert!(fresh.iter().all(|(status, _)| *status == Status::Pass), "{fresh:?}");
    for known in [0, 4] {
        assert_eq!(place.run(&ALL, &place.store, u64::MAX), (fresh.clone(), known, took));
    }
}

/// With a known pass in its place, the last check would have the steps that it does not have without a cache.
#[test]
fn a_pass_that_is_known_leaves_no_more_for_the_others() {
    let place = Place::new("left");
    let (_, _, [all, _]) = place.run(&ALL, &Store::Off, u64::MAX);
    let few = all - 10;
    let (fresh, ..) = place.run(&ALL, &Store::Off, few);
    assert_eq!(fresh[3].0, Status::Fail, "the steps end in the last one");
    place.run(&ALL, &place.store, u64::MAX);
    let (known, cached, _) = place.run(&ALL, &place.store, few);
    assert_eq!((known, cached), (fresh, 3), "its pass is known too, and was not to be had for so few");
}

/// A test that others start from is run once, and counts for each of them.
#[test]
fn what_a_check_takes_does_not_hang_on_those_before_it() {
    let place = Place::new("order");
    let took = |names: &[&str], of: &str| {
        let at = names.iter().position(|n| *n == of).unwrap();
        place.run(names, &Store::Off, u64::MAX).0[at].1
    };
    for of in ["near", "far"] {
        let alone = took(&[of], of);
        assert_eq!(took(&ALL, of), alone, "{of}");
        assert_eq!(took(&["far", "near", "first"], of), alone, "{of}");
    }
    let [first, far] = ["first", "far"].map(|n| took(&[n], n));
    assert!(far.steps > first.steps && far.longest == first.longest, "{far:?} {first:?}");
}
