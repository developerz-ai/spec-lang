//! Names that a body binds and nobody asks for: a `let`, a `var`, a parameter of a `fn` or a rule.
//!
//! A loop that only counts needs none of its numbers, so its variable is none of these. A body with a hole is not
//! finished: what is unread there may be read by what fills it.

use crate::access::CALLER;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn unread(p: &Program, out: &mut Vec<Diag>) {
    let bodies: Vec<Body<'_>> = p.own().map(|d| Body::of(p, d)).collect();
    let writes = bodies.iter().flat_map(|b| &b.writes).copied();
    // The `n` of the second side of `A(n) | B(n)` is said to be that of the first.
    let sides = bodies.iter().flat_map(|b| b.binds.iter().flatten()).map(|(_, at)| word(*at));
    let not_read: BTreeSet<Word> = writes.chain(sides).collect();
    let read: BTreeSet<Word> = p
        .names
        .iter()
        .filter_map(|n| match n.to {
            NameTarget::Local(bound) if bound != n.span && !not_read.contains(&word(n.span)) => Some(word(bound)),
            _ => None,
        })
        .collect();
    // What a part of a use of a kind asks for, its kind says.
    for body in bodies.iter().filter(|b| !b.open && !p.is_part(b.d)) {
        let d = &body.d;
        let info = p.info(*d);
        let params = match d {
            DeclRef::Fn(f) if p.func(*f).body.foreign().is_none() => &p.func(*f).params[..],
            DeclRef::Rule(r) if p.rule(*r).body.foreign().is_none() => &p.rule(*r).params[..],
            _ => &[],
        };
        let asked = match d {
            DeclRef::Rule(r) => asked_on_an_edge(p, *r) || !p.rows_asked(*d).is_empty(),
            DeclRef::Fn(f) => !p.func(*f).access.is_empty() && !p.rows_asked(*d).is_empty(),
            _ => false,
        };
        // What a parameter that is a place becomes, the caller reads; an owned value ends here, which `own` says.
        let looked_at = |x: &&Param| matches!(x.mode, Mode::Val | Mode::Ref) && !(asked && x.name == CALLER);
        for x in params.iter().filter(looked_at) {
            let Some(at) = binder(p, x.span, &x.name) else { continue };
            if !read.contains(&word(at)) {
                let what = format!("`{}` is asked for, and nothing asks about it", x.name);
                let note = "take it out, or say in a guard or the body what it decides";
                out.push(Diag::warning("W-LINT-UNUSED-PARAM", at, what).with_decl(p.qualified(info)).with_note(note));
            }
        }
        for arm in &body.binds {
            // `A(n) | B(n) => n` is an arm for each side, and the `n` it reads is said to be that of one of them.
            let is_read = |name: &str| arm.iter().any(|(n, at)| *n == name && read.contains(&word(*at)));
            let mut names: BTreeMap<&str, Vec<Span>> = BTreeMap::new();
            arm.iter().filter(|(n, _)| !is_read(n)).for_each(|(n, at)| names.entry(n).or_default().push(*at));
            // The names of a template are none of the program's.
            names.retain(|name, at| binder(p, at[0], name).is_some());
            // Every side of a `|` binds the same names, so one goes from all of them or from none.
            for (name, at) in names {
                let what = format!("nothing reads `{name}`");
                let d = Diag::warning("W-LINT-UNUSED-LOCAL", at[0], what).with_decl(p.qualified(info));
                out.push(at.iter().fold(d, |d, at| d.with_edit(*at, "_")));
            }
        }
        for (name, span) in &body.lets {
            let Some(at) = binder(p, *span, name) else { continue };
            if !read.contains(&word(at)) {
                let what = format!("nothing reads `{name}`");
                out.push(Diag::warning("W-LINT-UNUSED-LOCAL", at, what).with_decl(p.qualified(info)));
            }
        }
    }
}

/// Whether an `@edge` says who may take it by `r`: that asks about the caller, wherever it is written.
fn asked_on_an_edge(p: &Program, r: RuleId) -> bool {
    p.flows.iter().flat_map(|f| &f.edges).any(|e| e.via == Some(r) && e.by.is_some())
}

/// Where a word stands, by its file and its first byte.
type Word = (u32, u32);

fn word(s: Span) -> Word {
    (s.file.0, s.lo)
}

/// The word that binds `name` in `within`, the first of that name there.
fn binder(p: &Program, within: Span, name: &str) -> Option<Span> {
    let binders = p.names_in(within).filter(|n| n.to == NameTarget::Local(n.span)).map(|n| n.span);
    binders.into_iter().find(|s| p.snippet(*s) == name)
}

fn gives_owned(p: &Program, e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call { callee: Callee::Rule(r), .. } => p.rule(*r).result_own,
        ExprKind::Else { value, .. } => gives_owned(p, value),
        ExprKind::Take { how: Take::Move, .. } => true,
        _ => false,
    }
}

pub(crate) type Bound<'p> = Vec<(&'p str, Span)>;

/// What the arms bind, those together that are one in the source.
fn arms<'p>(arms: impl Iterator<Item = (usize, &'p Pattern)>, out: &mut Vec<Bound<'p>>) {
    let mut last = None;
    for (of, pattern) in arms {
        if last.replace(of) != Some(of) {
            out.push(Vec::new());
        }
        out.last_mut().into_iter().for_each(|names| bound(pattern, names));
    }
}

/// The names that a pattern binds.
pub(crate) fn bound<'p>(pattern: &'p Pattern, out: &mut Bound<'p>) {
    match pattern {
        Pattern::Bind(name, at) => out.push((name, *at)),
        Pattern::Variant { args, .. }
        | Pattern::Record { args, .. }
        | Pattern::Failure { args, .. }
        | Pattern::Call { args, .. } => args.iter().for_each(|a| bound(&a.pattern, out)),
        Pattern::Tuple(parts, _) => parts.iter().for_each(|x| bound(x, out)),
        Pattern::Wild | Pattern::Value(_) | Pattern::Range { .. } => {}
    }
}

/// What the bodies of a declaration bind and write.
struct Body<'p> {
    d: DeclRef,
    /// Each `let` and `var`, and its statement.
    lets: Vec<(&'p str, Span)>,
    /// The names that the pattern of an arm of the source binds, and where, those of every side of a `|`.
    binds: Vec<Bound<'p>>,
    /// The first word of each place that a statement writes without reading it.
    writes: Vec<Word>,
    /// It has a hole.
    open: bool,
}

impl<'p> Body<'p> {
    fn of(p: &'p Program, d: DeclRef) -> Self {
        let mut body = Body { d, lets: Vec::new(), binds: Vec::new(), writes: Vec::new(), open: false };
        let mut met = |s: &'p Stmt| match &s.kind {
            // An owned value is held, whoever reads it.
            StmtKind::Let { value, .. } if gives_owned(p, value) => {}
            StmtKind::Let { name, .. } => body.lets.push((name, s.span)),
            StmtKind::Match { arms: all, .. } => arms(all.iter().map(|a| (a.of, &a.pattern)), &mut body.binds),
            StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
                body.writes.push(word(place.span))
            }
            _ => {}
        };
        let exprs = exprs_of(p, d);
        exprs.iter().for_each(|e| walk_stmts_in_expr(p, e, &mut met));
        let steps = if let DeclRef::Test(t) = d { Some(&p.test(t).body) } else { None };
        steps.into_iter().for_each(|b| walk_stmts_in_block(p, b, &mut met));
        let (mut open, mut binds) = (false, Vec::new());
        let mut hole = |e: &'p Expr| match &e.kind {
            ExprKind::Hole { .. } => open = true,
            ExprKind::Is { pattern, .. } => arms([(0, &**pattern)].into_iter(), &mut binds),
            ExprKind::Match { arms: all, .. } => arms(all.iter().map(|a| (a.of, &a.pattern)), &mut binds),
            _ => {}
        };
        exprs.iter().for_each(|e| walk_expr(p, e, &mut hole));
        steps.into_iter().for_each(|b| walk_block(p, b, &mut hole));
        body.open = open;
        body.binds.extend(binds);
        body
    }
}
