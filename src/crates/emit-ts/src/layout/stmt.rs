//! Statements and declarations, one per line.

use super::assign::{assign, declare};
use super::doc::*;
use super::expr::{Place, expr};
use super::tree::*;
use super::ty::{Around, alias, annotation, member, params, signature, ty};

pub fn module(m: &Module<'_>) -> Doc {
    let mut out = vec![items(&m.items, stmt)];
    for (text, blank) in &m.trailing {
        out.extend([line(Line::Hard), Doc::from(*text), if *blank { line(Line::Blank) } else { nil() }]);
    }
    out.push(line(Line::Hard));
    seq(out)
}

fn items<T>(items: &[Item<'_, T>], print: impl Fn(&T) -> Doc) -> Doc {
    seq(items.iter().enumerate().map(|(i, it)| item(it, i == 0, line(Line::Hard), print(&it.node))))
}

/// `doc`, which prints `item`, after the comments of the item, and after `gap` or an empty line unless it is the
/// first.
pub fn item<T>(item: &Item<'_, T>, first: bool, gap: Doc, doc: Doc) -> Doc {
    let gap = match () {
        () if first => nil(),
        () if item.blank => line(Line::Blank),
        () => gap,
    };
    let comments = item.comments.iter().map(|(text, blank)| {
        let end = if *blank { Line::Blank } else { Line::Hard };
        seq([Doc::from(*text), line(end)])
    });
    seq([gap, seq(comments), doc])
}

/// `{ ... }`, each statement on its own line.
pub fn block(stmts: &Block<'_>) -> Doc {
    braces(stmts, stmt)
}

/// The block of an `if` or a `for`: an empty one still takes two lines.
fn branch(stmts: &Block<'_>) -> Doc {
    if stmts.is_empty() { seq(["{".into(), line(Line::Hard), "}".into()]) } else { block(stmts) }
}

fn braces<T>(of: &[Item<'_, T>], print: impl Fn(&T) -> Doc) -> Doc {
    if of.is_empty() { "{}".into() } else { seq(["{".into(), hard_block(items(of, print)), "}".into()]) }
}

fn exported(export: bool) -> Doc {
    if export { "export ".into() } else { nil() }
}

fn stmt(s: &Stmt<'_>) -> Doc {
    match s {
        Stmt::Import { types, what, from } => import(*types, what, from),
        Stmt::Let { export, keyword, name, ty, value } => {
            let name = expr(name, Place::Target);
            let declared = match value {
                Some(value) => declare(name, ty.as_ref(), value),
                None => seq([name, annotation(ty.as_ref())]),
            };
            seq([exported(*export), Doc::from(*keyword), space(), declared, ";".into()])
        }
        Stmt::Return(None) => "return;".into(),
        Stmt::Return(Some(e)) => {
            let doc = expr(e, Place::Return);
            let doc = if matches!(e, Expr::Binary { .. }) {
                group(seq([if_broken("(".into(), nil()), soft_block(doc), if_broken(")".into(), nil())]))
            } else {
                doc
            };
            seq(["return ".into(), doc, ";".into()])
        }
        Stmt::Expr(Expr::Assign { left, right }) => seq([assign(left, right), ";".into()]),
        Stmt::Expr(e) => {
            let doc = expr(e, Place::Statement);
            // A text alone would be a directive, as `"use strict"` is one.
            let doc = if matches!(e, Expr::Atom(Atom::Text, _)) { seq(["(".into(), doc, ")".into()]) } else { doc };
            seq([doc.guarded().unwrap_or(doc), ";".into()])
        }
        Stmt::If { test, then, els } => branches(test, then, els.as_deref()),
        Stmt::For { name, of, body } => seq([
            "for (const ".into(),
            Doc::from(*name),
            " of ".into(),
            expr(of, Place::Other),
            ") ".into(),
            branch(body),
        ]),
        Stmt::While { test, body } => {
            seq([group(seq(["while (".into(), group(soft_block(expr(test, Place::Test))), ") ".into()])), block(body)])
        }
        Stmt::Switch { of, cases } => {
            let head = group(seq(["switch (".into(), group(soft_block(expr(of, Place::Test))), ") {".into()]));
            seq([head, hard_block(join(cases.iter().map(case), line(Line::Hard))), "}".into()])
        }
        Stmt::Function { export, name, sig, body } => {
            seq([exported(*export), "function ".into(), Doc::from(*name), group(signature(sig)), space(), block(body)])
        }
        Stmt::Alias { export, name, ty } => seq([exported(*export), "type ".into(), alias(name, ty), ";".into()]),
        Stmt::Interface { export, name, extends, members } => {
            let head = heading("interface ", name, "extends", extends.as_ref(), space());
            let member = |m: &Member<'_>| seq([member(m), ";".into()]);
            seq([exported(*export), head, braces(members, member)])
        }
        Stmt::Class { export, name, implements, members } => {
            // After a heading of two lines, the `{` stands on its own.
            let end = if_broken(line(Line::Soft), space());
            let head = heading("class ", name, "implements", implements.as_ref(), end);
            seq([exported(*export), head, braces(members, class_member)])
        }
    }
}

fn case(c: &Case<'_>) -> Doc {
    let label = match &c.value {
        Some(value) => seq(["case ".into(), expr(value, Place::Other), ":".into()]),
        None => "default:".into(),
    };
    match () {
        () if c.braced => seq([label, space(), block(&c.body)]),
        () if c.body.is_empty() => label,
        () => seq([label, indent(seq([line(Line::Hard), items(&c.body, stmt)]))]),
    }
}

fn heading(keyword: &str, name: &str, relation: &str, of: Option<&Type<'_>>, end: Doc) -> Doc {
    let named = seq([keyword.into(), Doc::from(name)]);
    match of {
        None => seq([named, space()]),
        Some(t) => {
            let of = group(seq([relation.into(), indented_line(ty(t, Around::Other))]));
            group(seq([named, indented_line(of), end]))
        }
    }
}

fn import(types: bool, what: &Import<'_>, from: &str) -> Doc {
    let what = match what {
        Import::All(name) => seq(["* as ".into(), Doc::from(*name)]),
        Import::Names(names) => {
            let name =
                |(is_type, name): &(bool, &str)| seq([if *is_type { "type ".into() } else { nil() }, Doc::from(*name)]);
            group(seq(["{".into(), spaced_block(comma_list(names.iter().map(name))), "}".into()]))
        }
    };
    let keyword = if types { "import type " } else { "import " };
    seq([keyword.into(), what, " from ".into(), Doc::from(from), ";".into()])
}

fn branches(test: &Expr<'_>, then: &Body<'_>, els: Option<&Else<'_>>) -> Doc {
    let head = seq(["if (".into(), group(soft_block(expr(test, Place::Test))), ")".into()]);
    let body = match then {
        Body::Block(stmts) => seq([space(), branch(stmts)]),
        Body::One(s) => indented_line(stmt(s)),
    };
    let first = group(seq([head, body]));
    let between = if matches!(then, Body::Block(_)) { space() } else { line(Line::Hard) };
    match els {
        None => first,
        Some(Else::If(s)) => seq([first, between, "else ".into(), stmt(s)]),
        Some(Else::Block(stmts)) => seq([first, between, "else ".into(), branch(stmts)]),
    }
}

fn class_member(m: &ClassMember<'_>) -> Doc {
    match m {
        ClassMember::Field { name, later, ty, value: None } => {
            let name = if *later { seq([Doc::from(*name), "!".into()]) } else { Doc::from(*name) };
            seq([name, annotation(Some(ty)), ";".into()])
        }
        ClassMember::Field { name, ty, value: Some(value), .. } => {
            seq([declare(Doc::from(*name), Some(ty), value), ";".into()])
        }
        ClassMember::Method { name, sig, body } => {
            let sig =
                if *name == "constructor" && has_modifiers(sig) { constructor(sig) } else { group(signature(sig)) };
            seq([Doc::from(*name), sig, space(), block(body)])
        }
    }
}

/// `constructor(readonly a: A, ...)` declares fields.
fn has_modifiers(sig: &Signature<'_>) -> bool {
    sig.params.iter().any(|p| p.readonly)
}

/// Parameters that declare fields stand one per line.
fn constructor(sig: &Signature<'_>) -> Doc {
    let doc = seq([params(&sig.params), annotation(sig.result.as_ref())]);
    group_if(doc, sig.params.len() > 1)
}
