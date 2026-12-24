//! What a check's result hangs on, as one hash.

use crate::ENGINE;
use spec_lang_ident::{DeclEntry, Hash, Index};
use spec_lang_ir::visit::{exprs_of, named_types, walk_expr};
use spec_lang_ir::{DeclRef, ExprKind, InterpPart, Program, RuleKind, Ty, TypeDef};
use spec_lang_testing::{Check, Config, Reads, Table};
use spec_lang_wire::{Sha256, sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock, PoisonError};

/// The hash of `which`, worked out by `make` where nobody has yet. Two threads may both do so: it is the same one.
fn once<K: Ord>(known: &Mutex<BTreeMap<K, Hash>>, which: K, make: impl FnOnce() -> Hash) -> Hash {
    let all = || known.lock().unwrap_or_else(PoisonError::into_inner);
    let there = all().get(&which).copied();
    there.unwrap_or_else(|| {
        let now = make();
        all().insert(which, now);
        now
    })
}

/// The hash of all a check could read. Equal keys, equal results.
pub type Key = Hash;

/// The keys of one program's checks under one configuration.
///
/// Declarations stand in the order of their tables, not of their names: values of two types, the states a world is
/// drawn from and the laws that judge it are taken in that order. The order they are written in counts as well. It has
/// no meaning in the language, and that no stage of the toolchain gives it one is not for a cache to assume. Where a
/// run can see what a declaration is called, its name counts beside its identity; what is only renamed runs nothing.
#[derive(Debug)]
pub struct Keys<'a> {
    p: &'a Program,
    index: &'a Index,
    config: Config,
    reads: Reads<'a>,
    /// What every key begins with: the toolchain and the libraries. The interpreter starts every library's pretends,
    /// whoever uses them.
    begun: Sha256,
    /// Of each declaration, by its place in the index, all that counts where another one is checked.
    of_decls: Vec<OnceLock<[Hash; 2]>>,
    /// Of each declaration, all that a row of its table comes to: the same for every one of them.
    of_rows: Mutex<BTreeMap<DeclRef, Hash>>,
    /// Of each check, once it was asked for.
    of_checks: Mutex<BTreeMap<Check, Key>>,
}

impl<'a> Keys<'a> {
    /// `index` is the program's.
    pub fn of(p: &'a Program, index: &'a Index, config: &Config) -> Self {
        let mut begun = Sha256::new();
        begun.part(ENGINE.as_bytes());
        for library in &p.libraries {
            begun.part(library.name.as_bytes());
            begun.part(&library.hash);
        }
        begun.part(b"");
        let of_decls = vec![OnceLock::new(); index.decls.len()];
        let (of_rows, of_checks) = (Mutex::default(), Mutex::default());
        Keys { p, index, config: *config, reads: Reads::of(p, config), begun, of_decls, of_rows, of_checks }
    }

    /// The key of `check`.
    pub fn key(&self, check: Check) -> Key {
        once(&self.of_checks, check, || self.of_reads(check, &self.reads.by(check), true))
    }

    /// Where the reading of `check` starts: itself, and what it draws on without a name.
    pub(crate) fn roots(&self, check: Check) -> BTreeSet<DeclRef> {
        self.reads.by(check)
    }

    /// The key of a law without the laws that narrow its starts. With what those made of the worlds that were drawn
    /// ([`spec_lang_testing::Runner::begun`]) it says as much as [`Keys::key`]. `None`: no other law narrows them.
    pub fn apart(&self, check: Check) -> Option<Key> {
        let Check::Law(l) = check else { return None };
        let others: Vec<DeclRef> =
            self.reads.narrowed_by(l).into_iter().filter(|k| *k != l).map(DeclRef::Law).collect();
        let mut roots = self.reads.by(check);
        for k in &others {
            roots.remove(k);
        }
        (!others.is_empty()).then(|| self.of_reads(check, &roots, false))
    }

    /// Of all that `roots` come to. `narrowed`: also of which laws narrow the starts.
    fn of_reads(&self, check: Check, roots: &BTreeSet<DeclRef>, narrowed: bool) -> Key {
        let Keys { p, index, config, .. } = self;
        let mut h = self.begun.clone();
        let kind = check.kind();
        h.part(kind.as_str().as_bytes());
        let which = match (check, index.get(check.decl())) {
            // It draws nothing, so nothing comes of what the `fn` is called.
            (Check::Row(Table::Fn(_), row), Some(of)) => format!("{} {row}", of.id),
            _ => check.name(p),
        };
        h.part(which.as_bytes());
        samples(p, check, config).iter().for_each(|n| h.part(&n.to_be_bytes()));
        if let Check::Law(l) = check {
            // Which laws narrow its starts hangs on rules it does not read, those that write what the laws read.
            if narrowed {
                self.reads.narrowed_by(l).iter().for_each(|k| h.part(p.qualified(&p.law(*k).info).as_bytes()));
            }
            h.part(b"");
            // So do which rules lead to one, and how far time goes at once.
            let starting = self.reads.starting(l).into_iter().filter_map(|r| index.get(DeclRef::Rule(r)));
            starting.for_each(|d| h.part(d.id.as_bytes()));
            h.part(b"");
            self.reads.lengths(l).iter().for_each(|d| h.part(&d.to_be_bytes()));
            h.part(b"");
        }
        h.part(&self.read_by(check, roots).0);
        Hash(h.finish())
    }

    /// The hash of the declarations that `check` could come to.
    fn read_by(&self, check: Check, roots: &BTreeSet<DeclRef>) -> Hash {
        if !matches!(check, Check::Row(..)) {
            return self.reached(check, roots);
        }
        once(&self.of_rows, check.decl(), || self.reached(check, roots))
    }

    fn reached(&self, check: Check, roots: &BTreeSet<DeclRef>) -> Hash {
        let Keys { p, index, config, .. } = self;
        let mut h = Sha256::new();
        let roots: Vec<_> = roots.iter().copied().collect();
        let reached = index.places(&roots);
        let mut written: Vec<_> = (0u32..).zip(&reached).map(|(at, place)| (place, at)).collect();
        written.sort_unstable();
        h.part(&written.iter().flat_map(|(_, at)| at.to_be_bytes()).collect::<Vec<u8>>());
        let sees = Sees::of(p, index, check, &reached, config);
        for at in reached {
            let d = &index.decls[at];
            let named = sees.name(p, d.r);
            // Its own rows are what it checks. Those of another declaration do nothing here.
            let of = if d.r == check.decl() {
                entry(d, named, &d.body)
            } else {
                self.of_decls[at].get_or_init(|| [entry(d, false, &d.runs), entry(d, true, &d.runs)])
                    [usize::from(named)]
            };
            h.bytes(&of.0);
        }
        Hash(h.finish())
    }
}

/// What counts of a declaration: its identity, its name where a run can see it, and what it says.
fn entry(d: &DeclEntry, named: bool, says: &Hash) -> Hash {
    let name = if named { d.name.as_bytes() } else { b"" };
    Hash(sha256(&[d.id.as_bytes(), name, &says.0]))
}

/// The settings a check runs by.
fn samples(p: &Program, check: Check, c: &Config) -> Vec<u64> {
    match check {
        // The order in which what it starts arrives, and the ids it draws.
        Check::Row(..) | Check::Test(_) => vec![c.seed],
        Check::Property(_) => vec![c.seed, c.runs.into()],
        Check::Law(l) if p.law(l).trace().is_none() => vec![c.seed, c.runs.into()],
        Check::Law(_) => vec![c.seed, c.traces.into(), c.steps.into(), c.prefix.into(), c.reached_only.into()],
    }
}

/// Which names a run of a check can see.
#[derive(Clone, Copy)]
struct Sees {
    /// `w.level` finds the state in a world by its name.
    worlds: bool,
    /// The text of a step has the name of the rule or flow that made it.
    steps: bool,
    /// A test names the tasks it leaves waiting.
    tasks: bool,
}

impl Sees {
    fn of(p: &Program, index: &Index, check: Check, reached: &[usize], config: &Config) -> Sees {
        let worlds = match check {
            Check::Row(..) => false,
            Check::Test(t) | Check::Property(t) => p.test(t).params.iter().any(|x| matches!(x.ty, Ty::Trace(_))),
            Check::Law(l) => p.law(l).trace().is_some(),
        };
        // Only the check itself and the `fn`s it hands a step to can make a text of one. A digest is of the text of all
        // steps, and of the world at the end.
        let steps = match check {
            Check::Law(_) => reached.iter().any(|at| match index.decls[*at].r {
                law @ DeclRef::Law(_) => makes_text(p, law),
                DeclRef::Fn(f) => {
                    makes_text(p, DeclRef::Fn(f)) && p.func(f).params.iter().any(|x| can_be_a_step(p, index, &x.ty))
                }
                _ => false,
            }),
            // What a test's body does is not among its expressions.
            Check::Row(..) | Check::Test(_) | Check::Property(_) => worlds,
        };
        let tasks = matches!(check, Check::Test(_) | Check::Property(_) | Check::Row(Table::Test(_), _));
        Sees { worlds: worlds || config.digests, steps: steps || config.digests, tasks }
    }

    fn name(self, p: &Program, d: DeclRef) -> bool {
        match d {
            DeclRef::Fn(_) | DeclRef::Const(_) => false,
            DeclRef::State(_) => self.worlds,
            DeclRef::Rule(r) => self.steps || (self.tasks && p.rule(r).kind == RuleKind::Task),
            DeclRef::Flow(_) => self.steps,
            // The text of a value has the name of its type, and the seed of a test comes from its own.
            DeclRef::Type(_)
            | DeclRef::Test(_)
            | DeclRef::Law(_)
            | DeclRef::App(_)
            | DeclRef::Event(_)
            | DeclRef::Handler(_)
            | DeclRef::Pretend(_)
            | DeclRef::Note(_)
            | DeclRef::Kind(_)
            | DeclRef::Device(_) => true,
        }
    }
}

/// Whether a value of this type can be a step or hold one: the caller says what a type parameter is, and the type of a
/// step is a rule set.
fn can_be_a_step(p: &Program, index: &Index, ty: &Ty) -> bool {
    let mut named = Vec::new();
    named_types(ty, &mut named);
    let named: Vec<DeclRef> = named.into_iter().map(DeclRef::Type).collect();
    let is_rules = |d: &DeclEntry| matches!(d.r, DeclRef::Type(t) if matches!(p.ty(t).def, TypeDef::Rules(_)));
    is_open(ty) || index.reached(&named).into_iter().any(is_rules)
}

/// Whether a type parameter or a trace is in it.
fn is_open(ty: &Ty) -> bool {
    matches!(ty, Ty::Param(_) | Ty::Trace(_)) || ty.inside().into_iter().any(is_open)
}

/// Whether `d` holds a text that is made of a value.
fn makes_text(p: &Program, d: DeclRef) -> bool {
    let mut found = false;
    exprs_of(p, d).into_iter().for_each(|e| {
        walk_expr(p, e, &mut |e| {
            let ExprKind::Interp(parts) = &e.kind else { return };
            found |= parts.iter().any(|part| matches!(part, InterpPart::Expr(_)));
        });
    });
    found
}
