//! `prove`: what the program claims, one claim after the other: proven, refuted by a run, or neither, and why.
//!
//! What is proven is what the kernel took a certificate for (`crates/prove`). The evidence goes into the project's
//! ledger, [`Ledger::FILE`].

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Project};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ident::Space;
use spec_lang_ir::{DeclRef, Program, nearest};
use spec_lang_ledger::{Ledger, Level as Known, Row, With};
use spec_lang_lir::{GenericArg, LTy, Lir, lower};
use spec_lang_prove::draw::Decl;
use spec_lang_prove::run;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub use spec_lang_prove::run::{Counter, Level, Options, Report, Ruling};
pub use spec_lang_prove::{ENCODE, KERNEL};

/// What was found out.
#[derive(Debug, Default)]
pub struct Proved {
    pub reports: Vec<Report>,
    /// Promises that a run breaks, and defects of the toolchain.
    pub errors: Vec<Diag>,
    /// The evidence of the whole program; `None` when only some of it was asked about, or something is wrong.
    pub ledger: Option<Ledger>,
}

/// The claims of every function and rule, or of those `named`. The error is that there is no such declaration.
pub fn prove(loaded: &Loaded<Checked>, named: &[&str], options: Options) -> Result<Proved, String> {
    let lir = match lower(&loaded.program) {
        Ok(lir) => lir,
        Err(errors) => return Ok(Proved { errors, ..Proved::default() }),
    };
    let decls = wanted(&loaded.program.prog, &lir, named)?;
    let reports = match run::prove(&loaded.program.prog, &lir, &decls, options) {
        Ok(reports) => reports,
        Err(d) => return Ok(Proved { errors: vec![d], ..Proved::default() }),
    };
    let errors: Vec<Diag> = reports.iter().flat_map(Report::errors).collect();
    let ledger = (errors.is_empty() && named.is_empty()).then(|| ledger(loaded, &lir, &reports, options));
    Ok(Proved { reports, errors, ledger })
}

/// The declarations with these names, whole or without the module.
fn wanted(prog: &Program, lir: &Lir, named: &[&str]) -> Result<Vec<Decl>, String> {
    let all = run::declarations(prog, lir);
    if named.is_empty() {
        return Ok(all);
    }
    let mut out = BTreeSet::new();
    for name in named {
        let is = |d: &&Decl| d.info(lir).qualified == **name || d.info(lir).qualified.ends_with(&format!(".{name}"));
        let found: Vec<Decl> = all.iter().filter(is).copied().collect();
        if found.is_empty() {
            let names: Vec<String> = all.iter().map(|d| d.info(lir).qualified.clone()).collect();
            let near = nearest(name, names.iter()).map(|n| format!(": did you mean `{n}`?"));
            return Err(format!("no function and no rule is called `{name}`{}", near.unwrap_or_default()));
        }
        out.extend(found);
    }
    Ok(out.into_iter().collect())
}

fn ledger(loaded: &Loaded<Checked>, lir: &Lir, reports: &[Report], options: Options) -> Ledger {
    let index = loaded.index();
    let with = With { kernel: KERNEL, encode: ENCODE, steps: options.steps, runs: options.runs, seed: options.seed };
    let trusts: BTreeSet<String> = [format!("kernel@{KERNEL}:assumed"), format!("encode@{ENCODE}:sampled")].into();
    let mut rows = BTreeMap::new();
    for r in reports {
        let mut all = Sha256::new();
        for (id, hash) in index.closure(&said(loaded, lir, r.decl)) {
            all.part(id.as_bytes());
            all.bytes(&hash.0);
        }
        let hash = Space::Claim.of(spec_lang_ident::Hash(all.finish())).to_string();
        // An index that may not be there breaks no promise, and neither does a sum that may take more than 128 bits.
        let promised = || r.claims.iter().filter(|c| c.kind.promised());
        let proven = promised().filter(|c| matches!(c.level, Level::Proven { .. })).count();
        if let (Ok(count @ 1..), kind) = (u32::try_from(proven), "claims") {
            let level = Known::Proven { count };
            let row = Row { kind: kind.into(), level, hash: hash.clone(), trusts: trusts.clone() };
            rows.insert(format!("{}#claims", r.name), row);
        }
        for c in promised() {
            let level = match &c.level {
                Level::Proven { .. } => continue,
                Level::Unknown { counter: None, .. } if c.reached > 0 => Known::Sampled { runs: c.reached },
                Level::Unknown { .. } | Level::Refuted(_) => Known::Stated,
            };
            let row = Row { kind: c.kind.as_str().into(), level, hash: hash.clone(), trusts: BTreeSet::new() };
            rows.insert(c.key.clone(), row);
        }
    }
    Ledger { with, rows }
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
    let text = ledger.to_string();
    if fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(Kept::Unchanged);
    }
    match fs::write(&path, text) {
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
    /// How many claims are known so.
    pub fn count(&self, level: &str) -> usize {
        self.reports.iter().map(|r| r.count(level)).sum()
    }

    pub fn reply(&self, loaded: &Loaded<Checked>, kept: Option<Kept>) -> Reply {
        let sources = &loaded.program.prog.sources;
        let counter = |c: &Counter| {
            let world: Object = c.world.iter().fold(Object::new(), |o, (state, value)| o.set(state, value));
            Object::new().set("call", &c.call).set("world", world).set("says", &c.says).set("own", c.own)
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
                .set("reached", c.reached)
                .set_opt("certificate", steps)
                .set_opt("neverReached", never)
                .set_opt("why", why)
                .set_opt("run", broken)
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
        };
        let counts = ["proven", "refuted", "unknown"].iter().fold(Object::new(), |o, l| o.set(*l, self.count(l)));
        let result = Object::new()
            .set("counts", counts)
            .set("trusts", vec![format!("kernel@{KERNEL}:assumed"), format!("encode@{ENCODE}:sampled")])
            .set("declarations", self.reports.iter().map(report).collect::<Json>())
            .set("ledger", kept.map(|k| if k == Kept::Written { "written" } else { "unchanged" }));
        Reply::about(loaded, "prove", self.errors.is_empty(), result, Diagnostics::of(&self.errors, sources))
    }
}
