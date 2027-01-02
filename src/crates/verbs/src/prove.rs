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
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object, Sha256, shown};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub use spec_lang_prove::audit::{Branches, Side};
pub use spec_lang_prove::encode::NotSeen;
pub use spec_lang_prove::law::{Beside, Bound, Break, Lack, LawReport, Open, Standing, Where};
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
    /// What no declaration owns, and nobody looked into: only where the whole program was asked about.
    pub not_seen: Vec<(DeclRef, NotSeen)>,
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
    let not_seen = if named.is_empty() { run::arms(prog, &lir) } else { Vec::new() };
    let mut proved = Proved { reports, laws, errors, not_seen, ledger: None };
    if proved.errors.is_empty() && named.is_empty() {
        proved.ledger = Some(ledger(loaded, &lir, &proved, options));
    }
    Ok(proved)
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

fn ledger(loaded: &Loaded<Checked>, lir: &Lir, proved: &Proved, options: Options) -> Ledger {
    let Proved { reports, laws, not_seen, .. } = proved;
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
        if r.open().next().is_some() {
            rows.insert(format!("{}#unseen", r.name), unseen(r.open(), &hash));
        }
        // That a row is there breaks no promise either way: the line is for who is refused all the same.
        for c in r.claims.iter().filter(|c| c.denied) {
            let row = Row { kind: "access".into(), level: Known::Stated, ..unseen([], &hash) };
            rows.insert(c.key.clone(), row);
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
    for (d, n) in not_seen {
        let prog = &loaded.program.prog;
        let name = prog.qualified(prog.info(*d));
        rows.insert(format!("{name}#unseen"), unseen([n], &hash(loaded, &[*d])));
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

/// What nobody looked into: nothing is known of it.
fn unseen<'n>(all: impl IntoIterator<Item = &'n NotSeen>, hash: &str) -> Row {
    let trusts = all.into_iter().map(|n| format!("{}:stated", n.what)).collect();
    Row { kind: "unseen".into(), level: Known::Stated, hash: hash.into(), trusts, beside: BTreeMap::new() }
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

/// What became of the project's ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Written {
        lost: Vec<Lost>,
        /// Why nobody can tell what is lost: what stood there was no ledger, or one of an earlier format.
        unread: Option<String>,
    },
    Unchanged,
}

/// Writes the evidence beside the source, and says what is lost by it. What a later version wrote stays as it is.
pub fn keep(project: &Project, proved: &Proved, ledger: &Ledger) -> Result<Kept, Diag> {
    let path = project.dir().join(Ledger::FILE);
    let (mut lost, mut unread) = (Vec::new(), None);
    match fs::read_to_string(&path) {
        Ok(text) if Ledger::is_later(&text) => {
            return Err(stale(&path, Ledger::read(&text).err().unwrap_or_default() + ", and it stays as it is"));
        }
        Ok(text) => match Ledger::read(&text) {
            // One that another version wrote stays as it is while it says the same.
            Ok(old) if old == *ledger => return Ok(Kept::Unchanged),
            Ok(old) if is_later(old.with) => {
                return Err(stale(&path, of_a_later(old.with) + ", and it stays as it is"));
            }
            Ok(old) => lost = proved.lost(&old, ledger),
            Err(why) => unread = Some(why),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(stale(&path, e.to_string())),
    }
    match fs::write(&path, ledger.to_string()) {
        Ok(()) => Ok(Kept::Written { lost, unread }),
        Err(e) => Err(Diag::load(format!("{}: {e}", shown(path)))),
    }
}

/// What was proven in the evidence that was kept, and is not any more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    /// The claim or the law; the declaration where no single claim can be told.
    pub claim: String,
    /// Nobody can tell whether it stood there: the file has the number of what was proven, and no names.
    pub may_be_new: bool,
    pub why: String,
}

impl Lost {
    /// For a person: one that may be new does not read as lost.
    pub fn says(&self) -> String {
        let what = if self.may_be_new { "not proven, perhaps only new" } else { "no longer proven" };
        format!("{what}: {}: {}", self.claim, self.why)
    }
}

/// Whether a later version took this evidence: it may prove what this one cannot.
fn is_later(with: With) -> bool {
    with.kernel > KERNEL || with.encode > ENCODE
}

fn trusted_in(with: With) -> String {
    format!("kernel@{} and encode@{}", with.kernel, with.encode)
}

fn of_a_later(with: With) -> String {
    let now = format!("kernel@{KERNEL} and encode@{ENCODE}");
    format!("its proofs are of {}, a later spec-lang, and this one has {now}: that version reads it", trusted_in(with))
}

/// Holds the committed evidence against what the program earns, and changes nothing.
pub fn compare(project: &Project, ledger: &Ledger) -> Result<(), Diag> {
    let path = project.dir().join(Ledger::FILE);
    let text = fs::read_to_string(&path).map_err(|e| stale(&path, e.to_string()))?;
    differs(&text, ledger).map_or(Ok(()), |why| Err(stale(&path, why)))
}

pub(crate) fn stale(path: &Path, why: String) -> Diag {
    Diag::new(Severity::Error, "E-LEDGER", format!("{}: {why}", shown(path)))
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
    if is_later(old.with) {
        return Some(of_a_later(old.with));
    }
    if trusted_in(old.with) != trusted_in(ledger.with) {
        let (then, now) = (trusted_in(old.with), trusted_in(ledger.with));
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

    /// What `old` says is proven and `new`, the evidence of these reports, does not. The old one has no names of what was
    /// proven, but how many claims were, and each that was not: so every open claim that it does not have is named, and
    /// said to be perhaps a new one where that cannot be told.
    fn lost(&self, old: &Ledger, new: &Ledger) -> Vec<Lost> {
        let mut out = Vec::new();
        for (key, row) in &old.rows {
            let Known::Proven { count: was } = row.level else { continue };
            let because = |hash: Option<&String>, why: &str| {
                let (then, now) = (trusted_in(old.with), trusted_in(new.with));
                if then != now {
                    format!("the file is of {then}, this is {now}: {why}")
                } else if hash != Some(&row.hash) {
                    format!("its text is another, or that of something it reaches: {why}")
                } else if old.with != new.with {
                    format!("it was proved with other settings: {why}")
                } else {
                    why.to_string()
                }
            };
            if let Some(l) = self.laws.iter().find(|l| l.name == *key) {
                let why = match &l.standing {
                    Standing::Proven { .. } => continue,
                    Standing::Refuted(b) => b.says(),
                    Standing::Bounded { lack, .. } | Standing::Unknown { lack, .. } => lack.why.clone(),
                };
                let why = because(new.rows.get(key).map(|row| &row.hash), &why);
                out.push(Lost { claim: key.clone(), may_be_new: false, why });
                continue;
            }
            let name = key.strip_suffix("#claims").unwrap_or(key);
            let Some(r) = self.reports.iter().find(|r| r.name == name) else {
                let why = "it is gone".into();
                out.push(Lost { claim: name.into(), may_be_new: false, why });
                continue;
            };
            let of_it = |all: &'_ Ledger| -> Vec<(String, Row)> {
                let is = |k: &str| k.strip_prefix(name).is_some_and(|rest| rest.starts_with('#'));
                all.rows.iter().filter(|(k, _)| is(k)).map(|(k, row)| (k.clone(), row.clone())).collect()
            };
            let hash = of_it(new).into_iter().next().map(|(_, row)| row.hash);
            let is_claim = |row: &Row| !matches!(row.kind.as_str(), "claims" | "unseen" | "access");
            let then = was as usize + of_it(old).iter().filter(|(_, row)| is_claim(row)).count();
            let promised = || r.claims.iter().filter(|c| c.kind.promised());
            let is_proven = |c: &&Ruling| matches!(c.level, Level::Proven { .. });
            let (now, all) = (promised().filter(is_proven).count(), promised().count());
            // With the same text and as many claims as there were, each that is open and was not is one of them.
            let is_same = hash.as_ref() == Some(&row.hash);
            let may_be_new = !(is_same && all == then);
            let open: Vec<&Ruling> = promised().filter(|c| !is_proven(c) && !old.rows.contains_key(&c.key)).collect();
            for c in &open {
                let why = match &c.level {
                    Level::Unknown { why, counter: Some(k) } => format!("{why}, {}", k.call),
                    Level::Unknown { why, counter: None } => why.clone(),
                    Level::Refuted(k) => format!("a call breaks it, {}", k.call),
                    Level::Proven { .. } => continue,
                };
                out.push(Lost { claim: c.key.clone(), may_be_new, why: because(hash.as_ref(), &why) });
            }
            // The file has no names, and what is deleted from the text has none here either.
            if (was as usize).saturating_sub(now) > open.len() {
                let why = format!("{was} of its claims were proven, now {now}");
                out.push(Lost { claim: name.into(), may_be_new: false, why: because(hash.as_ref(), &why) });
            }
        }
        out
    }

    pub fn reply(&self, loaded: &Loaded<Checked>, kept: Option<Kept>) -> Reply {
        let sources = &loaded.program.prog.sources;
        let counter = |c: &Counter| {
            let world: Object = c.world.iter().fold(Object::new(), |o, (state, value)| o.set(state, value));
            Object::new().set("call", &c.call).set("world", world).set("says", &c.says).set("own", c.own)
        };
        let places = |all: &mut dyn Iterator<Item = Span>| {
            let all: Vec<String> = all.map(|at| sources.location(at).to_string()).collect();
            (!all.is_empty()).then_some(all)
        };
        let rests = |all: &BTreeSet<Rest>| {
            let one = |r: &Rest| {
                let o = Object::new().set("claim", &r.claim).set("level", r.level).set("why", &r.why);
                o.set_opt("call", r.call.as_ref())
            };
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
                .set_opt("refused", c.denied.then_some("Missing"))
                .set_opt("untested", places(&mut c.untested()))
                .set("reached", c.reached)
                .set_opt("certificate", steps)
                .set_opt("neverReached", never)
                .set_opt("rests", rests(&c.rests))
                .set_opt("why", why)
                .set_opt("run", broken)
        };
        let branches = |b: &Branches| {
            let one = |(at, side): (Span, Side)| {
                Object::new().set("at", sources.location(at).to_string()).set("side", side.as_str())
            };
            let untold = b.untold().map(one).collect::<Json>();
            Object::new()
                .set("all", b.count())
                .set("missed", b.missed().map(one).collect::<Json>())
                .set("untold", untold)
        };
        let piece = |n: &NotSeen| {
            Object::new().set("what", n.says()).set_opt("at", n.span.map(|s| sources.location(s).to_string()))
        };
        let report = |r: &Report| {
            Object::new()
                .set("name", &r.name)
                .set("caller", r.caller.as_str())
                .set("claims", r.claims.iter().map(claim).collect::<Json>())
                .set("notSeen", r.open().map(piece).collect::<Json>())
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
        let lacks = |o: Object, lack: &Lack| {
            o.set("why", &lack.why).set_opt("helps", (!lack.helps.is_empty()).then_some(&lack.helps))
        };
        let law = |l: &LawReport| {
            let o = Object::new()
                .set("name", &l.name)
                .set("at", sources.location(l.span).to_string())
                .set("level", l.standing.as_str())
                .set("rules", l.rules.clone())
                .set_opt("beside", beside(&l.beside))
                .set_opt("untested", places(&mut l.untested()))
                .set("looked", l.looked)
                .set("held", l.held)
                .set("branches", branches(&l.branches));
            match &l.standing {
                Standing::Proven { by, steps, leans } => {
                    let o = o.set("by", by.as_str()).set("certificate", *steps).set("leans", leans.clone());
                    o.set("trusts", trusted(true))
                }
                Standing::Refuted(b) => o.set("run", broken(b)),
                Standing::Bounded { bound, lack, open: all } => {
                    let of = Object::new().set("steps", bound.steps).set("values", i128::from(bound.values));
                    let of = of.set("closed", bound.closed);
                    lacks(o.set("bound", of), lack).set("open", all.iter().map(open).collect::<Json>())
                }
                Standing::Unknown { lack, open: all } => {
                    lacks(o, lack).set("open", all.iter().map(open).collect::<Json>())
                }
            }
        };
        let counts = ["proven", "refuted", "unknown"].iter().fold(Object::new(), |o, l| o.set(*l, self.count(l)));
        let result = Object::new()
            .set("counts", counts)
            .set("trusts", trusted(false))
            .set("declarations", self.reports.iter().map(report).collect::<Json>())
            .set("laws", self.laws.iter().map(law).collect::<Json>())
            .set("notSeen", self.not_seen.iter().map(|(_, n)| piece(n)).collect::<Json>())
            .set("ledger", kept.as_ref().map(|k| if *k == Kept::Unchanged { "unchanged" } else { "written" }));
        let result = match &kept {
            Some(Kept::Written { lost, unread }) => {
                let one = |l: &Lost| {
                    let o = Object::new().set("claim", &l.claim).set("why", &l.why);
                    o.set_opt("mayBeNew", l.may_be_new.then_some(true))
                };
                result.set("lost", lost.iter().map(one).collect::<Json>()).set_opt("unread", unread.as_ref())
            }
            Some(Kept::Unchanged) | None => result,
        };
        Reply::about(loaded, "prove", self.errors.is_empty(), result, Diagnostics::of(&self.errors, sources))
    }
}
