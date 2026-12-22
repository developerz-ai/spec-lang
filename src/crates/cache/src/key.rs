//! What a check's result hangs on, as one hash.

use crate::ENGINE;
use spec_lang_ident::{DeclEntry, Hash, Index};
use spec_lang_ir::laws::narrowing;
use spec_lang_ir::visit::{exprs_of, named_types, walk_expr};
use spec_lang_ir::{DeclRef, ExprKind, InterpPart, Program, Ty, TypeDef};
use spec_lang_testing::{Check, Config, Kind, Table, reads};
use spec_lang_wire::Sha256;

/// The hash of all a check could read. Equal keys, equal results.
pub type Key = Hash;

/// The key of `check` in the program of `index`.
///
/// Declarations stand in the order of their tables, not of their names: values of two types, the states a world is
/// drawn from and the laws that judge it are taken in that order. The order they are written in counts as well. It has
/// no meaning in the language, and that no stage of the toolchain gives it one is not for a cache to assume. Where a
/// run can see what a declaration is called, its name counts beside its identity; what is only renamed runs nothing.
pub fn key(p: &Program, index: &Index, check: Check, config: &Config) -> Key {
    let mut h = Sha256::new();
    let mut part = |bytes: &[u8]| h.part(bytes);
    part(ENGINE.as_bytes());
    let kind = check.kind();
    part(kind.as_str().as_bytes());
    let which = match (check, index.get(check.decl())) {
        // It draws nothing, so nothing comes of what the `fn` is called.
        (Check::Row(Table::Fn(_), row), Some(of)) => format!("{} {row}", of.id),
        _ => check.name(p),
    };
    part(which.as_bytes());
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
    let sees = Sees::of(p, index, check, &reached, config);
    for d in reached {
        part(d.id.as_bytes());
        part(if sees.name(d.r) { d.name.as_bytes() } else { b"" });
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

/// Which names a run of a check can see.
#[derive(Clone, Copy)]
struct Sees {
    /// `w.level` finds the state in a world by its name.
    worlds: bool,
    /// The text of a step has the name of the rule or flow that made it.
    steps: bool,
}

impl Sees {
    fn of(p: &Program, index: &Index, check: Check, reached: &[&DeclEntry], config: &Config) -> Sees {
        let worlds = match check {
            Check::Row(..) => false,
            Check::Test(t) | Check::Property(t) => p.test(t).params.iter().any(|x| matches!(x.ty, Ty::Trace(_))),
            Check::Law(_) => true,
        };
        // Only the check itself and the `fn`s it hands a step to can make a text of one. A digest is of the text of all
        // steps, and of the world at the end.
        let steps = match check {
            Check::Law(_) => reached.iter().any(|d| match d.r {
                DeclRef::Law(_) => makes_text(p, d.r),
                DeclRef::Fn(f) => makes_text(p, d.r) && p.func(f).params.iter().any(|x| can_be_a_step(p, index, &x.ty)),
                _ => false,
            }),
            // What a test's body does is not among its expressions.
            Check::Row(..) | Check::Test(_) | Check::Property(_) => worlds,
        };
        Sees { worlds: worlds || config.digests, steps: steps || config.digests }
    }

    fn name(self, d: DeclRef) -> bool {
        match d {
            DeclRef::Fn(_) | DeclRef::Const(_) => false,
            DeclRef::State(_) => self.worlds,
            DeclRef::Rule(_) | DeclRef::Flow(_) => self.steps,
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
