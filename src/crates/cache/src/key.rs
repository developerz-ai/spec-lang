//! What a check's result hangs on, as one hash.

use crate::ENGINE;
use spec_lang_ident::{Hash, Index};
use spec_lang_ir::Program;
use spec_lang_ir::laws::narrowing;
use spec_lang_testing::{Check, Config, Kind, reads};
use spec_lang_wire::Sha256;

/// The hash of all a check could read. Equal keys, equal results.
pub type Key = Hash;

/// The key of `check` in the program of `index`.
///
/// Declarations stand in the order of their tables, not of their names: values of two types, the states a world is
/// drawn from and the laws that judge it are taken in that order. The order they are written in counts as well. It has
/// no meaning in the language, and that no stage of the toolchain gives it one is not for a cache to assume. Each has
/// its name beside its identity, because a program can print it (`"{task}"`), and a seed comes from it.
pub fn key(p: &Program, index: &Index, check: Check, config: &Config) -> Key {
    let mut h = Sha256::new();
    let mut part = |bytes: &[u8]| h.part(bytes);
    part(ENGINE.as_bytes());
    let kind = check.kind();
    part(kind.as_str().as_bytes());
    part(check.name(p).as_bytes());
    samples(kind, config).iter().for_each(|n| part(&n.to_be_bytes()));
    if let Check::Law(l) = check {
        // Which laws narrow its starts hangs on rules it does not read, those that write what the laws read.
        narrowing(p, l).iter().for_each(|k| part(p.qualified(&p.law(*k).info).as_bytes()));
        part(b"");
    }
    // The interpreter starts every library's pretends, whoever uses them.
    for library in &p.libraries {
        part(library.name.as_bytes());
        part(&library.hash);
    }
    part(b"");
    let roots: Vec<_> = reads(p, check, config).into_iter().collect();
    let reached = index.reached(&roots);
    let mut written: Vec<_> = (0u64..).zip(&reached).map(|(at, d)| (index.place(d.r), at)).collect();
    written.sort_unstable();
    written.iter().for_each(|(_, at)| part(&at.to_be_bytes()));
    for d in reached {
        part(d.id.as_bytes());
        part(d.name.as_bytes());
        // Its own rows are what it checks. Those of another declaration do nothing here.
        part(if d.r == check.decl() { &d.body.0 } else { &d.runs.0 });
    }
    Hash(h.finish())
}

/// The settings a check of this kind runs by.
fn samples(kind: Kind, c: &Config) -> Vec<u64> {
    match kind {
        // The order in which what it starts arrives, and the ids it draws.
        Kind::Case | Kind::Test => vec![c.seed],
        Kind::Property => vec![c.seed, c.runs.into()],
        Kind::Law => vec![c.seed, c.traces.into(), c.steps.into(), c.prefix.into(), c.reached_only.into()],
    }
}
