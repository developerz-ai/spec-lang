//! A part of a declaration read by itself is the part it is in its place.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_syntax::ast::*;
use spec_lang_syntax::{Span, parse_args, parse_arms, parse_body, parse_file, parse_notes, parse_params, parse_stmts};
use std::fmt::Debug;
use support::{FILE, texts};

/// A tree without the places of its nodes.
fn shape(node: &impl Debug) -> String {
    let text = format!("{node:?}");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("Span {").into_iter().chain(rest.find("raw_offset: ")).min() {
        out.push_str(&rest[..at]);
        let end = if rest[at..].starts_with("Span {") {
            rest[at..].find('}').unwrap() + 1
        } else {
            rest[at..].find(',').unwrap()
        };
        rest = &rest[at + end..];
    }
    out + rest
}

struct Reread<'t> {
    text: &'t str,
    count: usize,
}

impl<'t> Reread<'t> {
    fn of(&self, span: Span) -> &'t str {
        &self.text[span.lo as usize..span.hi as usize]
    }

    fn same(&mut self, one: &impl Debug, other: &impl Debug) {
        assert_eq!(shape(one), shape(other));
        self.count += 1;
    }

    fn decl(&mut self, d: &Decl) {
        for n in &d.notes {
            self.same(&vec![n], &parse_notes(FILE, self.of(n.span)).unwrap());
            for a in n.args.iter().flatten() {
                self.same(&vec![a], &parse_args(FILE, self.of(a.span)).unwrap());
            }
        }
        if let Some((first, last)) = d.params.iter().flatten().zip(d.params.iter().flatten().last()).next() {
            self.same(d.params.as_ref().unwrap(), &parse_params(FILE, self.of(first.span.to(last.span))).unwrap());
        }
        match &d.tail {
            Tail::Children(children) => children.iter().for_each(|c| self.decl(c)),
            Tail::Body(body) => {
                let after = d.result.as_ref().map(|r| r.ty.span).or(d.params.iter().flatten().last().map(|p| p.span));
                let from = after.unwrap_or(d.name.span).hi as usize;
                let at = from + self.text[from..].find('=').unwrap() + 1;
                self.same(body, &parse_body(FILE, &self.text[at..d.span.hi as usize]).unwrap());
                match body {
                    Body::Value(v) => self.value(v),
                    Body::Machine(b) => self.block(b),
                    Body::Foreign { .. } => {}
                }
            }
            Tail::Semi => {}
        }
    }

    fn value(&mut self, v: &Value) {
        match v {
            Value::Expr(_) => {}
            Value::Block(b) => self.block(b),
            Value::Match(m) => {
                self.same(&m.arms, &parse_arms(FILE, self.inside(m.arms.iter().map(|a| a.span))).unwrap());
                m.arms.iter().for_each(|a| self.value(&a.value));
            }
        }
    }

    fn block(&mut self, b: &Block) {
        self.same(&b.stmts, &parse_stmts(FILE, self.inside(b.stmts.iter().map(|s| s.span))).unwrap());
    }

    fn inside(&self, spans: impl Iterator<Item = Span>) -> &'t str {
        spans.reduce(Span::to).map_or("", |all| self.of(all))
    }
}

#[test]
fn a_part_by_itself_is_what_it_is_in_its_place() {
    let mut count = 0;
    for (_, text) in texts() {
        let Ok(file) = parse_file(FILE, &text) else { continue };
        let mut reread = Reread { text: &text, count: 0 };
        file.decls.iter().for_each(|d| reread.decl(d));
        count += reread.count;
    }
    assert!(count > 2000, "only {count} parts");
}

#[test]
fn a_part_is_the_whole_text_or_an_error_in_it() {
    let error = |e: spec_lang_syntax::Diagnostic| format!("{}..{} {}", e.span.lo, e.span.hi, e.message);
    let stmts = |src: &str| parse_stmts(FILE, src).map(|s| s.len()).map_err(error);
    assert_eq!(stmts(""), Ok(0));
    assert_eq!(stmts("// nothing\n"), Ok(0));
    assert_eq!(stmts("a = 1; if b { c(); } // d"), Ok(2));
    assert_eq!(stmts("a = 1"), Err("5..5 expected `;`, found end of input".into()));
    // What closes more than it opened ends no block around it.
    assert_eq!(stmts("a(); } rule b() = { c();"), Err("5..6 expected an expression, found `}`".into()));
    assert_eq!(stmts("if a { b( }"), Err("10..11 expected an expression, found `}`".into()));
    let args = |src: &str| parse_args(FILE, src).map(|s| s.len()).map_err(error);
    assert_eq!(args("a -> 1, b else C,"), Ok(2));
    assert_eq!(args(""), Err("0..0 expected an expression, found end of input".into()));
    assert_eq!(args("a) @b(c"), Err("1..2 expected `,`, found `)`".into()));
    let notes = |src: &str| parse_notes(FILE, src).map(|s| s.len()).map_err(error);
    assert_eq!(notes("@a @b(1)"), Ok(2));
    assert_eq!(notes("@a fn"), Err("3..5 expected `@`, found name `fn`".into()));
    let body = |src: &str| parse_body(FILE, src).map(|_| ()).map_err(error);
    assert_eq!(body("a + 1;"), Ok(()));
    assert_eq!(body("a + 1"), Err("5..5 expected `;`, found end of input".into()));
    assert_eq!(body("1; fn g() = 2;"), Err("3..5 expected nothing after the body, found name `fn`".into()));
}
