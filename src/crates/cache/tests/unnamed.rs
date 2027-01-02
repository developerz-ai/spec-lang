//! What a trace draws on without a word of it in the law: a change there is a change of its key.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, Tested, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, checks};
use std::path::Path;

const FEW: Config = Config {
    seed: 0,
    runs: 6,
    traces: 12,
    steps: 10,
    prefix: 4,
    reached_only: false,
    verdict_only: false,
    jobs: 2,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: true,
};

fn cache(name: &str) -> Store {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("unnamed-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    Store::On(Cache::at(&dir))
}

/// The modules of `text`, `m0` and on, have a line `---` between them.
fn ran(text: &str, store: &Store) -> Tested {
    let modules = text.split("---\n").enumerate();
    let modules = modules.map(|(i, text)| (format!("m{i}"), format!("m{i}.slg"), text.to_string()));
    let p = load_sources(modules.collect()).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors));
    run(&p, &Index::of(&p.prog, &Moves::default()), &checks(&p.prog), FEW, store)
}

/// How many checks of `after` run when all of `before` are known, and that what is kept is what a fresh run gives.
fn again(name: &str, before: &str, after: &str) -> u32 {
    let store = cache(name);
    ran(before, &store);
    let (kept, fresh) = (ran(after, &store), ran(after, &Store::Off));
    let saw = |t: &Tested| t.report.checks.iter().map(|c| (c.name.clone(), c.took, c.digest)).collect::<Vec<_>>();
    assert_eq!(saw(&kept), saw(&fresh), "{name}");
    kept.cost.ran
}

const CLOCK: &str = "state at: List[Time]; rule look() = { at.push(now()); }
law forward(t: Trace[look]) = t.steps.all(s => s.at >= 0s);
";

#[test]
fn a_length_of_time_counts_wherever_it_stands() {
    let with = |far: &str| format!("{CLOCK}fn is_far(t: Time) -> Bool = t > {far};");
    assert_eq!(again("literal", &with("5s"), &with("7s")), 1);
    let with = |far: &str| format!("{CLOCK}const step: Int = {far}; const pause: Time = step * 1s;");
    assert_eq!(again("constant", &with("5"), &with("7")), 1);
    assert_eq!(again("no-change", &with("5"), &with("5")), 0);
}

#[test]
fn a_length_of_time_counts_nowhere_else() {
    let of = |far: &str| {
        format!(
            "state n: Int = 0; rule up() = {{ n = n + 1; }} law grows(t: Trace[up]) = t.states.all(w => w.n > -9);
            const pause: Time = {far};"
        )
    };
    assert_eq!(again("untimed", &of("5s"), &of("7s")), 0);
}

/// `hear` leads to a start only as long as nobody emits what it hears, and `tell` is in a module that the law never sees.
#[test]
fn who_emits_what_a_rule_hears_counts() {
    let of = |tell: &str| {
        format!(
            "use m1;
state n: 0..=99 = 0;
rule up() = {{ if n < 50 {{ n = n + 1; }} }}
@on(m1.told) rule hear() = {{ if n < 50 {{ n = n + 9; }} }}
law small(t: Trace[up]) = t.states.last.n + 1 <= 100;
---
pub event told();
state m: Int = 0;
rule tell() = {{ {tell} }}
"
        )
    };
    assert_eq!(again("emitter", &of("m = 1;"), &of("told.emit();")), 1);
}
