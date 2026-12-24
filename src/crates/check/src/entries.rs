//! `@uses(seats[Seat(org, user: user)].write)`: a rule writes the entries its note names, and the note names them where
//! it can ([decision 011](../../../../docs/decisions/011-writes-name-their-entries.md)).

use crate::effects::Effects;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::entries::{Answer, Head, Hidden, Key, Named, Step, Term, Write, answers, is_met, named_path, writes};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// `E-NOTE-ARG` for a key that is not read off the call and the world before it; `E-EFFECT-UNDECLARED` for each write
/// that is seen to go to an entry the note does not name.
pub(crate) fn check_entries(p: &Program, effects: &[Effects]) -> Vec<Diag> {
    let mut out = Vec::new();
    for (r, d) in rules(p).filter(|(_, d)| !d.entries.is_empty()) {
        let wrong = d.entries.iter().filter(|n| named_path(p, r, n).is_none());
        out.extend(wrong.map(|n| {
            let what = format!("`{}` names an entry by more than the parameters, the constants and the states", n.text);
            Diag::error("E-NOTE-ARG", n.place.span, what).with_decl(p.qualified(&d.info))
        }));
        let mut told = BTreeSet::new();
        let others = answers(p, r).into_iter().filter(|(_, answer)| *answer == Answer::Other);
        let once = others.filter(|(w, _)| told.insert((w.at.lo, w.at.hi, w.state)));
        out.extend(once.map(|(w, _)| match &w.hidden {
            Some(h) => hidden(p, d, &w, h, effects),
            None => another(p, d, &w).with_decl(p.qualified(&d.info)),
        }));
    }
    out
}

fn rules(p: &Program) -> impl Iterator<Item = (RuleId, &RuleDecl)> {
    let ids =
        p.modules.iter().flat_map(|m| &m.decls).filter_map(|d| if let DeclRef::Rule(r) = d { Some(*r) } else { None });
    ids.map(|r| (r, p.rule(r))).filter(|(_, d)| !p.is_core(&d.info))
}

/// `w` goes to an entry that the note of `d` does not name.
fn another(p: &Program, d: &RuleDecl, w: &Write) -> Diag {
    let named: Vec<&Named> = d.entries.iter().filter(|n| n.state() == Some(w.state)).collect();
    let names = named.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join(", ");
    let state = &p.state(w.state).info.name;
    let what = match w.through {
        Some(r) if w.path.is_empty() || w.path.contains(&Step::At(Key::Hidden)) => {
            format!("`{}` may write any entry of `{state}`", p.rule(r).info.name)
        }
        Some(r) => format!("`{}` writes an entry of `{state}` here that `@uses` does not name", p.rule(r).info.name),
        None if w.path.is_empty() => format!("this writes all of `{state}`, and `@uses` names entries"),
        None if matches!(w.path[0], Step::At(Key::Each(_))) => {
            format!("this writes every entry of `{state}` in turn, and `@uses` names some")
        }
        None => format!("this writes an entry of `{state}` that `@uses` does not name"),
    };
    let mut diag = Diag::error("E-EFFECT-UNDECLARED", w.at, what).with_expected(names, p.snippet(w.at));
    if let [n] = named[..]
        && w.through.is_none()
        && let Some(edit) = named_key(p, d, w.at, n)
    {
        diag = diag.with_alternative(format!("write the entry it names, `{}`", edit.text), vec![edit]);
    }
    if let Some((note, text)) = widened(d, w.state) {
        let does = format!("let it write any entry: `{}`", named[0].label);
        diag = diag.with_alternative(does, vec![Edit { span: note, text }]);
    }
    diag
}

/// A rule that `d` calls does not tell which entry it writes, and `d` names some: told where it writes, with the note
/// that would say it.
fn hidden(p: &Program, d: &RuleDecl, w: &Write, h: &Hidden, effects: &[Effects]) -> Diag {
    let callee = p.rule(h.rule);
    let state = &p.state(w.state).info.name;
    let named: Vec<&Named> = d.entries.iter().filter(|n| n.state() == Some(w.state)).collect();
    let names = listed(named.iter().map(|n| n.text.trim_end_matches(".write")));
    let what = format!(
        "this may be any entry of `{state}`, and `{}`, which calls `{}`, writes {names} only",
        d.info.name, callee.info.name
    );
    let mut diag = Diag::error("E-EFFECT-UNDECLARED", h.at, what).with_decl(p.qualified(&callee.info));
    let keys = named.iter().filter_map(|n| match n.place.path.first() {
        Some(PlaceStep::Index(_)) => key_term(p, d, n).and_then(|t| text(p, callee, &from_inside(&t, &h.given)?)),
        _ => None,
    });
    let entries: Vec<String> = keys.map(|key| format!("{state}[{key}].write")).collect();
    if !entries.is_empty() && p.state(w.state).info.module == callee.info.module {
        let mut clauses = effects[h.rule.index()].labels(p, callee.info.module);
        clauses.remove(&format!("{state}.write"));
        clauses.extend(entries);
        let note = format!("@uses({})", clauses.into_iter().collect::<Vec<_>>().join(", "));
        let at = Span::new(callee.info.span.file, callee.info.span.lo, callee.info.span.lo);
        diag = diag.with_alternative(
            format!("say which: `{note}`, asked at the write"),
            vec![Edit { span: at, text: note + "\n" }],
        );
    }
    if let Some((note, text)) = widened(d, w.state) {
        let does = format!("let `{}` write any entry: `{}`", d.info.name, named[0].label);
        diag = diag.with_alternative(does, vec![Edit { span: note, text }]);
    }
    diag
}

/// The first key that `n` names, as a term of its rule.
fn key_term(p: &Program, d: &RuleDecl, n: &Named) -> Option<Term> {
    let r = rules(p).find(|(_, x)| std::ptr::eq(*x, d))?.0;
    match named_path(p, r, n)?.into_iter().next()? {
        Step::At(Key::Seen(mut terms)) => terms.pop(),
        _ => None,
    }
}

/// `t` of a caller as the called rule can say it, whose parameters were `given` these.
fn from_inside(t: &Term, given: &[(String, Key)]) -> Option<Term> {
    if let Some((name, _)) = given.iter().find(|(_, key)| *key == Key::Seen(vec![t.clone()])) {
        return Some(Term::Param(Name::new(name)));
    }
    match t {
        Term::Param(_) => None,
        Term::Made(head, args) => {
            Some(Term::Made(head.clone(), args.iter().map(|x| from_inside(x, given)).collect::<Option<_>>()?))
        }
        other => Some(other.clone()),
    }
}

/// The note of `d` with all of `state` in the place of its entries.
fn widened(d: &RuleDecl, state: StateId) -> Option<(Span, String)> {
    let mut clauses: Vec<String> = Vec::new();
    for (text, label) in d.uses.iter().zip(d.labels()) {
        let is_of = d.entries.iter().any(|n| n.text == *text && n.state() == Some(state));
        let clause = if is_of { label } else { text.clone() };
        if !clauses.contains(&clause) {
            clauses.push(clause);
        }
    }
    Some((d.info.uses_span?, format!("@uses({})", clauses.join(", "))))
}

/// The key at `at` as `n` says it, where the body means the same by it.
fn named_key(p: &Program, d: &RuleDecl, at: Span, n: &Named) -> Option<Edit> {
    let Some(PlaceStep::Index(name)) = n.place.path.first() else { return None };
    let mut is_same = true;
    walk_expr(p, name, &mut |x| {
        is_same &= !matches!(x.kind, ExprKind::State(_) | ExprKind::Call { callee: Callee::Effect(_), .. })
    });
    let mut key = None;
    walk_stmts_in_expr(p, d.body.expr()?, &mut |s| {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } =
            &s.kind
            && place.span == at
        {
            key = match (place.path.first(), &s.kind) {
                (Some(PlaceStep::Index(key)), _) => Some(key.span),
                (None, StmtKind::Mutate { op: MutOp::Insert | MutOp::Remove, args, .. }) => {
                    args.first().map(|a| a.span)
                }
                _ => None,
            };
        }
    });
    let edit = Edit { span: key?, text: p.snippet(name.span).to_string() };
    (is_same && p.snippet(edit.span) != edit.text).then_some(edit)
}

/// `W-LINT-EFFECT-UNUSED` for a note that is wider than its rule: it says any entry where the rule says which, or it
/// names one that no write goes to. What a kind says of every use may be wider than one of them.
pub(crate) fn lint_entries(p: &Program) -> Vec<Diag> {
    let mut out = Vec::new();
    for (r, d) in
        rules(p).filter(|(_, d)| d.info.uses_span.is_some_and(|at| d.info.wrote(at)) && d.body.expr().is_some())
    {
        let writes = writes(p, r);
        let all_seen =
            |s| of(&writes, s).all(|w| w.path.iter().all(|x| !matches!(x, Step::At(Key::Unseen | Key::Hidden))));
        for n in d.entries.iter().filter(|n| !writes.iter().any(|w| is_met(p, r, n, w))) {
            if n.state().is_some_and(all_seen) {
                let what = format!("`@uses` names `{}`, and no write goes there", n.text);
                out.push(Diag::warning("W-LINT-EFFECT-UNUSED", n.span, what).with_decl(p.qualified(&d.info)));
            }
        }
        let states: BTreeSet<StateId> = writes.iter().map(|w| w.state).collect();
        let narrower: Vec<_> = states
            .into_iter()
            .filter_map(|s| entries_of(p, d, s, of(&writes, s)))
            .filter(|(label, _)| d.uses.contains(label))
            .collect();
        let Some(at) = d.info.uses_span.filter(|_| !narrower.is_empty()) else { continue };
        let name =
            |u: &String| narrower.iter().find(|(label, _)| label == u).map_or(u.clone(), |(_, names)| names.join(", "));
        let note = format!("@uses({})", d.uses.iter().map(name).collect::<Vec<_>>().join(", "));
        let labels = listed(narrower.iter().map(|(label, _)| label.as_str()));
        let names = listed(narrower.iter().flat_map(|(_, names)| names).map(|n| n.trim_end_matches(".write")));
        let what = format!("`@uses` lists {labels}, but the body writes {names} only");
        let diag = Diag::warning("W-LINT-EFFECT-UNUSED", at, what).with_decl(p.qualified(&d.info));
        out.push(diag.with_edit(at, note));
    }
    out
}

fn of(writes: &[Write], s: StateId) -> impl Iterator<Item = &Write> {
    writes.iter().filter(move |w| w.state == s)
}

fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.map(|n| format!("`{n}`")).collect::<Vec<_>>().join(" and ")
}

/// For each state of which `d` is seen to write only entries that a note is asked to name: the label of all of it, and
/// those of the entries.
pub(crate) fn entries_written(p: &Program, d: &RuleDecl) -> Vec<(String, Vec<String>)> {
    let Some((r, _)) = rules(p).find(|(_, x)| std::ptr::eq(*x, d)) else { return Vec::new() };
    let writes = writes(p, r);
    let states: BTreeSet<StateId> = writes.iter().map(|w| w.state).collect();
    states.into_iter().filter_map(|s| entries_of(p, d, s, of(&writes, s))).collect()
}

/// The same of the one state `s`.
fn entries_of<'w>(
    p: &Program,
    d: &RuleDecl,
    s: StateId,
    writes: impl Iterator<Item = &'w Write>,
) -> Option<(String, Vec<String>)> {
    let info = &p.state(s).info;
    let state = if info.module == d.info.module {
        info.name.clone()
    } else {
        format!("{}.{}", p.module(info.module).name.rsplit('.').next()?, info.name)
    };
    let label = format!("{state}.write");
    let mut names = Vec::new();
    for w in writes {
        let Some(Step::At(Key::Seen(terms))) = w.path.first() else { return None };
        for t in terms {
            let name = format!("{state}[{}].write", if t.is_plain() { text(p, d, t)? } else { return None });
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    (!names.is_empty()).then_some((label, names))
}

/// `t` as the note of `d` writes it. `None`: by no name that `d` has.
fn text(p: &Program, d: &RuleDecl, t: &Term) -> Option<String> {
    let own = |info: &DeclInfo| (info.module == d.info.module).then(|| info.name.clone());
    let all = |args: &[Term]| args.iter().map(|x| text(p, d, x)).collect::<Option<Vec<_>>>();
    let given = |name: &str, fields: &[Field], args: &[Term]| {
        let mut out = Vec::new();
        for (i, (field, arg)) in fields.iter().zip(args).enumerate().filter(|(_, (_, arg))| **arg != Term::Omitted) {
            let arg = text(p, d, arg)?;
            out.push(if i == 0 { arg } else { format!("{}: {arg}", field.name) });
        }
        Some(format!("{name}({})", out.join(", ")))
    };
    Some(match t {
        Term::Param(name) => name.to_string(),
        Term::Const(c) => own(&p.constant(*c).info)?,
        Term::State(s) => own(&p.state(*s).info)?,
        Term::Fresh => "Id.fresh()".to_string(),
        Term::Bool(b) => b.to_string(),
        Term::Int(n) => n.to_string(),
        Term::Text(t) => quote(t),
        Term::Variant(ty, tag) => match &p.ty(*ty).def {
            TypeDef::Sum(variants) => variants.get(*tag as usize)?.name.clone(),
            _ => return None,
        },
        Term::Made(Head::Field(name), args) => format!("{}.{name}", all(args)?.pop()?),
        Term::Made(Head::Tuple, args) => match &all(args)?[..] {
            [one] => format!("({one},)"),
            args => format!("({})", args.join(", ")),
        },
        Term::Made(Head::Call(Callee::Record(ty)), args) => match &p.ty(*ty).def {
            TypeDef::Record(fields) => given(&p.ty(*ty).info.name, fields, args)?,
            _ => return None,
        },
        Term::Made(Head::Call(Callee::Variant(ty, tag)), args) => match &p.ty(*ty).def {
            TypeDef::Sum(variants) => {
                let v = variants.get(*tag as usize)?;
                given(&v.name, &v.fields, args)?
            }
            _ => return None,
        },
        Term::Unit | Term::Num(_) | Term::Lit(_) | Term::Omitted | Term::Made(..) => return None,
    })
}
