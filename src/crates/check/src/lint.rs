//! Warnings: what is legal but probably not meant.

use crate::effects::infer;
use crate::entries::lint_entries;
use crate::neighbours::unnamed_neighbours;
use crate::unread::unread;
use spec_lang_diag::{Diag, Edit};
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
    unread(p, &mut out);
    unnamed_neighbours(p, &mut out);
    lonely_events(p, &mut out);
    tests_without_expectations(p, &mut out);
    let (fn_effects, effects) = infer(p);
    let fns = p.fns.iter().map(|f| (&f.info, &f.uses, &f.uses)).zip(&fn_effects);
    let labels: Vec<Vec<String>> = p.rules.iter().map(RuleDecl::labels).collect();
    let rules = p.rules.iter().zip(&labels).map(|(r, labels)| (&r.info, &r.uses, labels)).zip(&effects);
    effects_unused(p, fns.chain(rules).filter(|((info, ..), _)| !p.is_core(info)), &mut out);
    out.extend(lint_entries(p));
    inert_laws(p, &effects, &mut out);
    out
}

fn why(p: &Program, out: &mut Vec<Diag>) {
    let parts = |info: &DeclInfo| info.origin.as_ref().is_some_and(|o| !o.role.is_empty());
    let open = |info: &DeclInfo| info.is_pub && info.why.is_none() && !p.is_core(info) && !parts(info);
    for r in p.rules.iter().filter(|r| open(&r.info)) {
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

/// The words of a module that lean on a `use`, with what they mean: not those of the `use` items themselves, nor a state in
/// `@uses(board.tasks.write)`, which is called by its module whether or not a `use` binds that.
fn names_in<'p>(p: &'p Program, m: &Module) -> Vec<&'p NameUse> {
    let Some(tree) = &m.ast else { return Vec::new() };
    let within = |outer: Span, n: &NameUse| outer.lo <= n.span.lo && n.span.hi <= outer.hi;
    let notes = tree.decls.iter().flat_map(|d| &d.notes);
    let labels: Vec<Span> = notes.filter(|n| n.path.dotted() == "uses").map(|n| n.span).collect();
    let here = p.names.iter().filter(|n| n.span.file == tree.span.file);
    here.filter(|n| !tree.uses.iter().any(|u| within(u.span, n)))
        .filter(|n| matches!(n.to, NameTarget::Decl(DeclRef::Handler(_))) || !labels.iter().any(|l| within(*l, n)))
        .collect()
}

/// A module or a declaration is used by a word that means it, and a module by one of its words, `@audit` or `mail`; a
/// library also by an app of its shape.
fn unused_uses(p: &Program, out: &mut Vec<Diag>) {
    for m in p.modules.iter().skip(1) {
        let names = names_in(p, m);
        let shaped = |library: Option<&str>| {
            let mut own = p.apps.iter().filter(|a| a.info.module == m.id);
            library.is_some() && own.any(|a| a.shape.as_deref() == library)
        };
        // `given` of `vocab`, which the template of a kind calls and no table has.
        let asked = |module: ModuleId| m.words.asks.contains(&module);
        for u in &m.uses {
            let word = names.iter().filter_map(|n| declared(&n.to)).any(|d| p.comes_through(d, u));
            let (is_used, span, name) = match u {
                UseItem::Module { module, span, alias } => {
                    let named = names.iter().any(|n| n.to == NameTarget::Module(*module)) || asked(*module);
                    (named || shaped(p.module(*module).library.as_deref()), *span, alias)
                }
                // `tools.two()` leans on `use tools;`, and only `two()` on `use tools.two;`.
                UseItem::Decl { decl, span, name } => {
                    let bare = |n: &&&NameUse| !behind_a_dot(p, n.span);
                    (names.iter().filter(bare).any(|n| declared(&n.to) == Some(*decl)), *span, name)
                }
                UseItem::Vocabulary { name, span } => {
                    let library = p.library(name).map(|l| l.module);
                    (shaped(Some(name)) || library.is_some_and(asked), *span, name)
                }
            };
            if !is_used && !word {
                out.push(
                    Diag::warning("W-LINT-UNUSED-USE", span, format!("`{name}` is used nowhere in {}", m.name))
                        .with_decl(m.name.clone())
                        .with_edit(span, ""),
                );
            }
        }
    }
}

fn behind_a_dot(p: &Program, word: Span) -> bool {
    let before = p.sources.get(word.file).and_then(|f| f.text.get(..word.lo as usize));
    before.is_some_and(|text| text.trim_end().ends_with('.'))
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
    for d in p.own() {
        for r in refs_of(p, d) {
            if let Target::Decl(to @ DeclRef::State(_)) = r.to {
                if r.kind == RefKind::Writes {
                    written.insert(to)
                } else {
                    useful.insert(to)
                };
            }
        }
        useful.extend(world_reads(p, d).into_iter().map(DeclRef::State));
    }
    for d in p.own() {
        let info = p.info(d);
        let lintable = matches!(d, DeclRef::Fn(_) | DeclRef::Type(_) | DeclRef::Const(_) | DeclRef::State(_));
        // A kind gives every use the same parts, whether or not this program asks for each.
        if !lintable || info.is_pub || useful.contains(&d) || p.is_part(d) {
            continue;
        }
        let what = if written.contains(&d) { "is written and never read" } else { "is not used anywhere" };
        let said = Diag::warning("W-LINT-UNUSED-DECL", info.name_span, format!("`{}` {what}", info.name));
        out.push(ways_out(p, d, said, written.contains(&d)).with_decl(p.qualified(info)));
    }
}

/// Something that nobody names is for another module, or for nobody. What is written has a place in some rule: a check
/// that reads it says why.
fn ways_out(p: &Program, d: DeclRef, said: Diag, is_written: bool) -> Diag {
    let Some(decl) = p.ast_of(d) else { return said };
    let public = Edit { span: Span { hi: decl.kind.span.lo, ..decl.kind.span }, text: "pub ".into() };
    let said = said.with_alternative("`pub`: it is for whoever uses this module", vec![public]);
    if is_written {
        return said.with_alternative("a test or a law reads it", Vec::new());
    }
    said.with_alternative("without it", vec![Edit { span: decl.span, text: String::new() }])
}

/// An event that no rule emits: whoever listens never runs. Or that nobody hears, though no other program could: only a
/// `pub` one is for those who come later.
fn lonely_events(p: &Program, out: &mut Vec<Diag>) {
    let emitted = p.emitted();
    for d in p.own() {
        let DeclRef::Event(id) = d else { continue };
        let e = p.event(id);
        let listener = e.listeners.first().map(|l| p.qualified(&p.rule(l.rule).info));
        let what = match (emitted.contains(&id), listener) {
            (false, Some(rule)) => format!("no rule emits `{}`, so `{rule}` never runs", e.info.name),
            (false, None) if !e.info.is_pub => format!("no rule emits `{}`", e.info.name),
            (true, None) if !e.info.is_pub => format!("nobody listens to `{}`", e.info.name),
            _ => continue,
        };
        out.push(Diag::warning("W-LINT-UNUSED-DECL", e.info.name_span, what).with_decl(p.qualified(&e.info)));
    }
}

fn tests_without_expectations(p: &Program, out: &mut Vec<Diag>) {
    let parents: BTreeSet<TestId> = p
        .tests
        .iter()
        .flat_map(|t| &t.given)
        .chain(p.laws.iter().flat_map(|l| &l.given))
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

/// Each declaration comes with its `@uses` as written, and with the labels of it, which name no entry.
fn effects_unused<'p>(
    p: &'p Program,
    decls: impl Iterator<Item = ((&'p DeclInfo, &'p Vec<String>, &'p Vec<String>), &'p crate::effects::Effects)>,
    out: &mut Vec<Diag>,
) {
    for ((info, written, uses), e) in decls {
        // What a kind says of every use may be wider than one of them.
        if info.uses_span.is_some_and(|at| !info.wrote(at)) {
            continue;
        }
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
                let mut d = Diag::warning("W-LINT-EFFECT-UNUSED", info.name_span, msg).with_decl(p.qualified(info));
                if let Some(at) = info.uses_span {
                    let has = |(_, label): &(&String, &String)| inferred.contains(*label);
                    let mut stay: Vec<&str> = written.iter().zip(uses).filter(has).map(|(w, _)| w.as_str()).collect();
                    stay.extend(read.as_deref().filter(|label| only_read && !uses.iter().any(|u| u == label)));
                    d = d.with_edit(at, format!("@uses({})", stay.join(", ")));
                }
                out.push(d);
            }
        }
    }
}

/// A law that reads states by name checks nothing about a rule that has no say in them: it writes none, causes nobody
/// to and writes nothing that a rule which does reads, as a guard may. A law that asks for the steps of a rule by name
/// is about that rule too, and a crash stops every one.
fn inert_laws(p: &Program, effects: &[crate::effects::Effects], out: &mut Vec<Diag>) {
    for d in p.own() {
        let DeclRef::Law(l) = d else { continue };
        let l = p.law(l);
        let Some((_, set)) = l.trace() else { continue };
        let reads = world_reads(p, d);
        if reads.is_empty() {
            continue;
        }
        let mut matter = reads.clone();
        let steps = p.caused_by(set);
        loop {
            let known = matter.len();
            for e in steps.iter().map(|r| &effects[r.index()]) {
                if !e.writes.is_disjoint(&matter) {
                    matter.extend(&e.reads);
                }
            }
            if matter.len() == known {
                break;
            }
        }
        let named = |r: RuleId| {
            refs_of(p, d).iter().any(|x| x.kind == RefKind::Matches && x.to == Target::Decl(DeclRef::Rule(r)))
        };
        let inert: Vec<&str> = set
            .rules
            .iter()
            .filter(|r| {
                let caused = p.caused_by(&TraceSet { rules: vec![**r], writers: Vec::new() });
                caused.iter().all(|c| effects[c.index()].writes.is_disjoint(&matter))
                    && !named(**r)
                    && **r != p.core.ids.crash
            })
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
