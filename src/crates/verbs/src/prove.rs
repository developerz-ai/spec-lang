//! `prove`: what the program claims, one claim after the other: proven, refuted by a run, or neither, and why.
//!
//! What is proven is what the kernel took a certificate for (`crates/prove`). The evidence goes into the project's
//! ledger, [`Ledger::FILE`].

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Project};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ident::Space;
use spec_lang_ir::{DeclRef, LawId, Program, nearest};
use spec_lang_ledger::{Ledger, Level as Known, Row, With};
use spec_lang_lir::{GenericArg, LTy, Lir, lower};
use spec_lang_prove::draw::Decl;
use spec_lang_prove::{law, run};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub use spec_lang_prove::audit::{Branches, Side};
pub use spec_lang_prove::law::{Beside, Bound, Break, LawReport, Open, Standing, Where};
pub use spec_lang_prove::rests::Rest;
pub use spec_lang_prove::run::{Counter, Level, Options, Report, Ruling};
pub use spec_lang_prove::{ENCODE, KERNEL};

/// What was found out.
#[derive(Debug, Default)]
pub struct Proved {
    pub reports: Vec<Report>,
    pub laws: Vec<LawReport>,
    /// Promises and laws that a run breaks, and defects of the toolchain.
    pub errors: Vec<Diag>,
    /// The evidence of the whole program; `None` when only some of it was asked about, or something is wrong.
    pub ledger: Option<Ledger>,
}

/// The claims of every function and rule and every law, or those `named`. The error is that there is no such declaration.
pub fn prove(loaded: &Loaded<Checked>, named: &[&str], options: Options) -> Result<Proved, String> {
    let lir = match lower(&loaded.program) {
        Ok(lir) => lir,
        Err(errors) => return Ok(Proved { errors, ..Proved::default() }),
    };
    let prog = &loaded.program.prog;
    let (decls, laws) = wanted(prog, &lir, named)?;
    let reports = match run::prove(prog, &lir, &decls, options) {
        Ok(reports) => reports,
        Err(d) => return Ok(Proved { errors: vec![d], ..Proved::default() }),
    };
    let laws = law::prove(prog, &lir, &laws, &reports, options);
    let errors: Vec<Diag> =
        reports.iter().flat_map(Report::errors).chain(laws.iter().flat_map(LawReport::errors)).collect();
    let ledger = (errors.is_empty() && named.is_empty()).then(|| ledger(loaded, &lir, (&reports, &laws), options));
    Ok(Proved { reports, laws, errors, ledger })
}

/// The declarations with these names, whole or without the module, and the laws. Without a name, all of them.
fn wanted(prog: &Program, lir: &Lir, named: &[&str]) -> Result<(Vec<Decl>, Vec<LawId>), String> {
    let (decls, laws) = (run::declarations(prog, lir), law::laws(prog, lir));
    if named.is_empty() {
        return Ok((decls, laws));
    }
    let of_decl = |d: &Decl| &d.info(lir).qualified;
    let of_law = |l: &LawId| &lir.law(*l).info.qualified;
    let (mut some, mut some_laws) = (BTreeSet::new(), BTreeSet::new());
    for name in named {
        let is = |qualified: &String| qualified == name || qualified.ends_with(&format!(".{name}"));
        let found: Vec<Decl> = decls.iter().filter(|d| is(of_decl(d))).copied().collect();
        let found_laws: Vec<LawId> = laws.iter().filter(|l| is(of_law(l))).copied().collect();
        if found.is_empty() && found_laws.is_empty() {
            let near = nearest(name, decls.iter().map(of_decl).chain(laws.iter().map(of_law)));
            let near = near.map(|n| format!(": did you mean `{n}`?")).unwrap_or_default();
            return Err(format!("no function, no rule and no law is called `{name}`{near}"));
        }
        some.extend(found);
        some_laws.extend(found_laws);
    }
    Ok((some.into_iter().collect(), some_laws.into_iter().collect()))
}

/// What a proof leans on, each with its level; one of a law on `room` too: a call that makes a number, a text or a
/// collection too large for the machine is stopped and is no step, and nothing here says that none does.
pub fn trusted(of_a_law: bool) -> Vec<String> {
    let mut out = vec![format!("kernel@{KERNEL}:assumed"), format!("encode@{ENCODE}:sampled")];
    out.extend(of_a_law.then(|| "room:assumed".to_string()));
    out
}

fn ledger(loaded: &Loaded<Checked>, lir: &Lir, (reports, laws): (&[Report], &[LawReport]), options: Options) -> Ledger {
    let with = With { kernel: KERNEL, encode: ENCODE, steps: options.steps, runs: options.runs, seed: options.seed };
    let trusts: BTreeSet<String> = trusted(false).into_iter().collect();
    let mut rows = BTreeMap::new();
    for r in reports {
        let hash = hash(loaded, &said(loaded, lir, r.decl));
        // An index that may not be there breaks no promise, and neither does a sum that may take more than 128 bits.
        let promised = || r.claims.iter().filter(|c| c.kind.promised());
        let proven: Vec<&Ruling> = promised().filter(|c| matches!(c.level, Level::Proven { .. })).collect();
        if let Ok(count @ 1..) = u32::try_from(proven.len()) {
            let level = Known::Proven { count };
            let rests = proven.iter().flat_map(|c| &c.rests).map(|r| format!("{}:{}", r.claim, r.level));
            let trusts = trusts.iter().cloned().chain(rests).collect();
            let row = Row { kind: "claims".into(), level, hash: hash.clone(), trusts, beside: BTreeMap::new() };
            rows.insert(format!("{}#claims", r.name), row);
        }
        for c in promised() {
            if matches!(c.level, Level::Proven { .. }) {
                continue;
            }
            let level = c.sampled().map_or(Known::Stated, |runs| Known::Sampled { runs });
            let (kind, trusts) = (c.kind.as_str().into(), BTreeSet::new());
            rows.insert(c.key.clone(), Row { kind, level, hash: hash.clone(), trusts, beside: BTreeMap::new() });
        }
    }
    for l in laws {
        // With the rules a caller may have called before, and the laws it leans on: what they say is a part of the proof.
        let (level, leans, trusts): (_, _, BTreeSet<String>) = match &l.standing {
            Standing::Proven { leans, .. } => {
                (Known::Proven { count: 1 }, &leans[..], trusted(true).into_iter().collect())
            }
            Standing::Bounded { bound: Bound { steps, values, .. }, .. } => {
                (Known::Bounded { steps: *steps, values: *values }, &[][..], BTreeSet::new())
            }
            Standing::Unknown { .. } if l.held > 0 => (Known::Sampled { runs: l.held }, &[][..], BTreeSet::new()),
            Standing::Unknown { .. } | Standing::Refuted(_) => (Known::Stated, &[][..], BTreeSet::new()),
        };
        let with = l.rules.iter().chain(leans).filter_map(|name| loaded.index().by_name(name)).map(|d| d.r);
        let hash = hash(loaded, &std::iter::once(DeclRef::Law(l.law)).chain(with).collect::<Vec<_>>());
        let beside = l.beside.iter().map(|b| (b.name.clone(), b.writes.iter().cloned().collect())).collect();
        rows.insert(l.name.clone(), Row { kind: "law".into(), level, hash, trusts, beside });
    }
    Ledger { with, rows }
}

/// Of these declarations and all they lean on.
fn hash(loaded: &Loaded<Checked>, of: &[DeclRef]) -> String {
    let mut all = Sha256::new();
    for (id, hash) in loaded.index().closure(of) {
        all.part(id.as_bytes());
        all.bytes(&hash.0);
    }
    Space::Claim.of(spec_lang_ident::Hash(all.finish())).to_string()
}

/// What a claim of `d` hangs on in the text: the declaration and, of an instance, the types it is made for.
fn said(loaded: &Loaded<Checked>, lir: &Lir, d: Decl) -> Vec<DeclRef> {
    let mut out: Vec<DeclRef> = run::written(&loaded.program.prog, lir, d).into_iter().collect();
    let mut open: Vec<&LTy> = d.info(lir).args.iter().filter_map(GenericArg::ty).collect();
    while let Some(t) = open.pop() {
        open.extend(t.inside());
        if let LTy::Named(id) = t {
            let info = &lir.ty(*id).info;
            let name = info.qualified.split('[').next().unwrap_or(&info.qualified);
            out.extend(loaded.index().by_name(name).map(|d| d.r));
            open.extend(info.args.iter().filter_map(GenericArg::ty));
        }
    }
    out
}

/// What became of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Written,
    /// It said the same.
    Unchanged,
}

/// Writes the evidence beside the source.
pub fn keep(project: &Project, ledger: &Ledger) -> Result<Kept, Diag> {
    let path = project.dir().join(Ledger::FILE);
    // One that another version wrote stays as it is while it says the same.
    let old = fs::read_to_string(&path).ok().and_then(|old| Ledger::read(&old).ok());
    if old.is_some_and(|old| old == *ledger) {
        return Ok(Kept::Unchanged);
    }
    match fs::write(&path, ledger.to_string()) {
        Ok(()) => Ok(Kept::Written),
        Err(e) => Err(Diag::load(format!("{}: {e}", path.display()))),
    }
}

/// Holds the committed evidence against what the program earns, and changes nothing.
pub fn compare(project: &Project, ledger: &Ledger) -> Result<(), Diag> {
    let path = project.dir().join(Ledger::FILE);
    let text = fs::read_to_string(&path).map_err(|e| stale(&path, e.to_string()))?;
    differs(&text, ledger).map_or(Ok(()), |why| Err(stale(&path, why)))
}

pub(crate) fn stale(path: &Path, why: String) -> Diag {
    Diag::new(Severity::Error, "E-LEDGER", format!("{}: {why}", path.display()))
}

/// Why the evidence that was kept is not `ledger`.
pub(crate) fn differs(kept: &str, ledger: &Ledger) -> Option<String> {
    let old = match Ledger::read(kept) {
        Ok(old) => old,
        Err(why) => return Some(why),
    };
    if old == *ledger {
        return None;
    }
    let trusted = |with: With| format!("kernel@{} and encode@{}", with.kernel, with.encode);
    if trusted(old.with) != trusted(ledger.with) {
        let (then, now) = (trusted(old.with), trusted(ledger.with));
        return Some(format!("its proofs are of {then}, and none counts for {now}: `spec-lang prove` writes it anew"));
    }
    let names: BTreeSet<&String> = old.rows.keys().chain(ledger.rows.keys()).collect();
    let changed: Vec<&str> =
        names.into_iter().filter(|n| old.rows.get(*n) != ledger.rows.get(*n)).map(String::as_str).collect();
    let what = match changed.as_slice() {
        [] => "it was taken with other settings".to_string(),
        [first] => format!("`{first}` is not as it says"),
        [first, rest @ ..] => format!("`{first}` and {} more are not as it says", rest.len()),
    };
    Some(format!("{what}; `spec-lang prove` writes it anew"))
}

impl Proved {
    /// How many claims of functions and rules are known so.
    pub fn count(&self, level: &str) -> usize {
        self.reports.iter().map(|r| r.count(level)).sum()
    }

    pub fn reply(&self, loaded: &Loaded<Checked>, kept: Option<Kept>) -> Reply {
        let sources = &loaded.program.prog.sources;
        let counter = |c: &Counter| {
            let world: Object = c.world.iter().fold(Object::new(), |o, (state, value)| o.set(state, value));
            Object::new().set("call", &c.call).set("world", world).set("says", &c.says).set("own", c.own)
        };
        let rests = |all: &BTreeSet<Rest>| {
            let one = |r: &Rest| Object::new().set("claim", &r.claim).set("level", r.level).set("why", r.why);
            (!all.is_empty()).then(|| all.iter().map(one).collect::<Json>())
        };
        let claim = |c: &Ruling| {
            let (why, broken) = match &c.level {
                Level::Proven { .. } => (None, None),
                Level::Refuted(k) => (None, Some(counter(k))),
                Level::Unknown { why, counter: k } => (Some(why.clone()), k.as_ref().map(counter)),
            };
            let (steps, never) = match c.level {
                Level::Proven { steps, never } => (Some(steps), never.then_some(true)),
                Level::Refuted(_) | Level::Unknown { .. } => (None, None),
            };
            Object::new()
                .set("claim", &c.key)
                .set("kind", c.kind.as_str())
                .set("promised", c.kind.promised())
                .set("at", sources.location(c.span).to_string())
                .set("level", c.level.as_str())
                .set_opt("over", c.over.clone())
                .set("reached", c.reached)
                .set_opt("certificate", steps)
                .set_opt("neverReached", never)
                .set_opt("rests", rests(&c.rests))
                .set_opt("why", why)
                .set_opt("run", broken)
        };
        let branches = |b: &Branches| {
            let missed = b
                .missed()
                .map(|(at, side)| Object::new().set("at", sources.location(at).to_string()).set("side", side.as_str()));
            Object::new().set("all", b.count()).set("missed", missed.collect::<Json>())
        };
        let report = |r: &Report| {
            let not_seen = r.not_seen.iter().map(|n| {
                Object::new().set("what", &n.what).set_opt("at", n.span.map(|s| sources.location(s).to_string()))
            });
            Object::new()
                .set("name", &r.name)
                .set("caller", r.caller.as_str())
                .set("claims", r.claims.iter().map(claim).collect::<Json>())
                .set("notSeen", not_seen.collect::<Json>())
                .set("runs", r.audit.runs)
                .set("untried", r.audit.untried)
                .set("branches", branches(&r.audit.branches))
        };
        let pairs =
            |of: &[(String, String)]| -> Object { of.iter().fold(Object::new(), |o, (name, v)| o.set(name, v)) };
        let broken = |b: &Break| {
            let o = Object::new().set("calls", b.calls.clone()).set("fails", b.fails).set("world", pairs(&b.world));
            o.set("with", pairs(&b.with)).set("reached", b.reached)
        };
        let open = |o: &Open| {
            let (at, rule) = match &o.at {
                Where::Start => ("start", None),
                Where::World => ("world", None),
                Where::Step(rule) => ("step", Some(rule)),
                Where::Values => ("values", None),
            };
            let to = Object::new().set("at", at).set_opt("rule", rule).set("ways", o.ways.clone()).set("why", &o.why);
            to.set("without", o.without.clone())
        };
        let beside = |all: &[Beside]| {
            let writers = all.iter().map(|b| Object::new().set("name", &b.name).set("writes", b.writes.clone()));
            Some(Object::new().set("says", Beside::says(all)?).set("writers", writers.collect::<Json>()))
        };
        let law = |l: &LawReport| {
            let o = Object::new()
                .set("name", &l.name)
                .set("at", sources.location(l.span).to_string())
                .set("level", l.standing.as_str())
                .set("rules", l.rules.clone())
                .set_opt("beside", beside(&l.beside))
                .set("held", l.held)
                .set("branches", branches(&l.branches));
            match &l.standing {
                Standing::Proven { by, steps, leans } => {
                    let o = o.set("by", by.as_str()).set("certificate", *steps).set("leans", leans.clone());
                    o.set("trusts", trusted(true))
                }
                Standing::Refuted(b) => o.set("run", broken(b)),
                Standing::Bounded { bound, why, open: all } => {
                    let of = Object::new().set("steps", bound.steps).set("values", i128::from(bound.values));
                    let of = of.set("closed", bound.closed);
                    o.set("bound", of).set("why", why).set("open", all.iter().map(open).collect::<Json>())
                }
                Standing::Unknown { why, open: all } => {
                    o.set("why", why).set("open", all.iter().map(open).collect::<Json>())
                }
            }
        };
        let counts = ["proven", "refuted", "unknown"].iter().fold(Object::new(), |o, l| o.set(*l, self.count(l)));
        let result = Object::new()
            .set("counts", counts)
            .set("trusts", trusted(false))
            .set("declarations", self.reports.iter().map(report).collect::<Json>())
            .set("laws", self.laws.iter().map(law).collect::<Json>())
            .set("ledger", kept.map(|k| if k == Kept::Written { "written" } else { "unchanged" }));
        Reply::about(loaded, "prove", self.errors.is_empty(), result, Diagnostics::of(&self.errors, sources))
    }
}
