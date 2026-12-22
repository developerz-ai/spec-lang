//! Warnings: what is legal but probably not meant.

use crate::effects::infer;
use spec_lang_diag::Diag;
use spec_lang_ir::refs::{RefKind, Target, refs_of, world_reads};
use spec_lang_ir::visit::walk_stmts_in_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

pub(crate) fn lint(p: &Program) -> Vec<Diag> {
    let mut out = Vec::new();
    why(p, &mut out);
    unused_uses(p, &mut out);
    unused_decls(p, &mut out);
    tests_without_expectations(p, &mut out);
    let (fn_effects, effects) = infer(p);
    let fns = p.fns.iter().map(|f| (&f.info, &f.uses)).zip(&fn_effects);
    let rules = p.rules.iter().map(|r| (&r.info, &r.uses)).zip(&effects);
    effects_unused(p, fns.chain(rules), &mut out);
    inert_laws(p, &effects, &mut out);
    out
}

fn why(p: &Program, out: &mut Vec<Diag>) {
    for r in p.rules.iter().filter(|r| r.info.is_pub && r.info.why.is_none()) {
        out.push(
            Diag::warning(
                "W-LINT-WHY",
                r.info.name_span,
                "a pub rule without `@why`: the reason is what tests and laws are traced to",
            )
            .with_decl(p.qualified(&r.info))
            .with_edit(Span::new(r.info.span.file, r.info.span.lo, r.info.span.lo), "@why(\"...\")\n"),
        );
    }
}

/// What the words of a module mean that lean on a `use`: not those of the `use` items themselves, nor a state in
/// `@uses(board.tasks.write)`, which is called by its module whether or not a `use` binds that.
fn names_in<'p>(p: &'p Program, m: &Module) -> Vec<&'p NameTarget> {
    let Some(tree) = &m.ast else { return Vec::new() };
    let within = |outer: Span, n: &NameUse| outer.lo <= n.span.lo && n.span.hi <= outer.hi;
    let notes = tree.decls.iter().flat_map(|d| &d.notes);
    let labels: Vec<Span> = notes.filter(|n| n.path.dotted() == "uses").map(|n| n.span).collect();
    let here = p.names.iter().filter(|n| n.span.file == tree.span.file);
    here.filter(|n| !tree.uses.iter().any(|u| within(u.span, n)))
        .filter(|n| matches!(n.to, NameTarget::Decl(DeclRef::Handler(_))) || !labels.iter().any(|l| within(*l, n)))
        .map(|n| &n.to)
        .collect()
}

/// A module or a declaration is used by a word that means it, a library also by an app of its shape.
fn unused_uses(p: &Program, out: &mut Vec<Diag>) {
    for m in p.modules.iter().skip(1) {
        let names = names_in(p, m);
        let library_used = |name: &str| {
            let Some(lib) = p.library(name) else { return false };
            let shaped = p.apps.iter().any(|a| a.info.module == m.id && a.shape.as_deref() == Some(name));
            shaped
                || names.iter().any(|to| match to {
                    NameTarget::Decl(DeclRef::Note(n)) => p.declared_by(&p.note(*n).info) == name,
                    NameTarget::Decl(DeclRef::Handler(h)) => p.library_handlers(lib).any(|x| x == *h),
                    _ => false,
                })
        };
        for u in &m.uses {
            let (is_used, span, name) = match u {
                UseItem::Module { module, span, alias } => {
                    let named = names.iter().any(|to| **to == NameTarget::Module(*module));
                    (named || p.module(*module).library.as_deref().is_some_and(library_used), *span, alias)
                }
                UseItem::Decl { decl, span, name } => (names.iter().any(|to| declared(to) == Some(*decl)), *span, name),
                UseItem::Vocabulary { name, span } => (library_used(name), *span, name),
            };
            if !is_used {
                out.push(
                    Diag::warning("W-LINT-UNUSED-USE", span, format!("`{name}` is used nowhere in {}", m.name))
                        .with_decl(m.name.clone())
                        .with_edit(span, ""),
                );
            }
        }
    }
}

/// The declaration a word leans on: a variant is its type's.
fn declared(to: &NameTarget) -> Option<DeclRef> {
    match to {
        NameTarget::Decl(d) => Some(*d),
        NameTarget::Variant(t, _) => Some(DeclRef::Type(*t)),
        _ => None,
    }
}

/// A private type, constant or `fn` that no other declaration names, and a private state that none reads: a write,
/// and the `@uses` that says so, do not make it useful.
fn unused_decls(p: &Program, out: &mut Vec<Diag>) {
    let elsewhere = |d: &DeclRef, n: &NameUse| {
        let own = p.info(*d).span;
        n.span.file != own.file || n.span.lo < own.lo || own.hi < n.span.hi
    };
    let named = p.names.iter().filter_map(|n| declared(&n.to).filter(|d| elsewhere(d, n)));
    let mut useful: BTreeSet<DeclRef> = named.filter(|d| !matches!(d, DeclRef::State(_))).collect();
    let mut written = BTreeSet::new();
    for d in p.modules.iter().flat_map(|m| &m.decls) {
        for r in refs_of(p, *d) {
            if let Target::Decl(to @ DeclRef::State(_)) = r.to {
                if r.kind == RefKind::Writes {
                    written.insert(to)
                } else {
                    useful.insert(to)
                };
            }
        }
        useful.extend(world_reads(p, *d).into_iter().map(DeclRef::State));
    }
    for d in p.modules.iter().skip(1).flat_map(|m| &m.decls) {
        let info = p.info(*d);
        let lintable = matches!(d, DeclRef::Fn(_) | DeclRef::Type(_) | DeclRef::Const(_) | DeclRef::State(_));
        if !lintable || info.is_pub || useful.contains(d) {
            continue;
        }
        let what = if written.contains(d) { "is written and never read" } else { "is not used anywhere" };
        out.push(
            Diag::warning("W-LINT-UNUSED-DECL", info.name_span, format!("`{}` {what}", info.name))
                .with_decl(p.qualified(info)),
        );
    }
}

fn tests_without_expectations(p: &Program, out: &mut Vec<Diag>) {
    let parents: BTreeSet<TestId> = p
        .tests
        .iter()
        .flat_map(|t| t.given.iter())
        .filter_map(|g| if let Given::Test { test, .. } = g { Some(*test) } else { None })
        .collect();
    for (i, t) in p.tests.iter().enumerate() {
        let id = TestId(u32::try_from(i).unwrap_or(0));
        if parents.contains(&id) || !t.cases.is_empty() {
            continue;
        }
        let mut expects = false;
        let as_expr = Expr::new(ExprKind::Block(t.body.clone()), t.body.span);
        walk_stmts_in_expr(p, &as_expr, &mut |s| {
            expects |= matches!(s.kind, StmtKind::Assert(_) | StmtKind::Expect { .. })
        });
        if !expects {
            out.push(
                Diag::warning(
                    "W-LINT-NO-EXPECT",
                    t.info.name_span,
                    "a test with no `assert` and no `->` step checks only that nothing fails",
                )
                .with_decl(p.qualified(&t.info)),
            );
        }
    }
}

fn effects_unused<'p>(
    p: &'p Program,
    decls: impl Iterator<Item = ((&'p DeclInfo, &'p Vec<String>), &'p crate::effects::Effects)>,
    out: &mut Vec<Diag>,
) {
    for ((info, uses), e) in decls {
        let inferred = e.labels(p, info.module);
        for u in uses {
            let read = u.strip_suffix(".write").map(|s| format!("{s}.read"));
            let only_read = read.as_ref().is_some_and(|x| inferred.contains(x));
            if !inferred.contains(u) {
                let msg = if only_read {
                    format!("`@uses` lists `{u}`, but the body only reads it")
                } else {
                    format!("`@uses` lists `{u}`, but the body never has that effect")
                };
                out.push(Diag::warning("W-LINT-EFFECT-UNUSED", info.name_span, msg).with_decl(p.qualified(info)));
            }
        }
    }
}

/// A law that reads states by name, over a rule that writes none of them,
/// checks nothing about that rule.
fn inert_laws(p: &Program, effects: &[crate::effects::Effects], out: &mut Vec<Diag>) {
    for d in p.modules.iter().flat_map(|m| &m.decls) {
        let DeclRef::Law(l) = d else { continue };
        let l = p.law(*l);
        let Some((_, set)) = l.trace() else { continue };
        let reads = world_reads(p, *d);
        if reads.is_empty() {
            continue;
        }
        let inert: Vec<&str> = set
            .rules
            .iter()
            .filter(|r| effects[r.index()].writes.is_disjoint(&reads))
            .map(|r| p.rule(*r).info.name.as_str())
            .collect();
        if !inert.is_empty() {
            let read: Vec<&str> = reads.iter().map(|s| p.state(*s).info.name.as_str()).collect();
            out.push(
                Diag::warning(
                    "W-LINT-LAW-INERT",
                    l.info.name_span,
                    format!("{} write(s) none of {}, so this law checks nothing about them", inert.join(", "), read.join(", ")),
                )
                .with_decl(p.qualified(&l.info))
                .with_note("narrow the Trace to the rules that can change what the law reads, or keep it as a guard against future edits"),
            );
        }
    }
}
