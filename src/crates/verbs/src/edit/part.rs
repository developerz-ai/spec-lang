//! The parts of a declaration an edit can name, called as the diagnostics call them: `guard[1]`, `case[0]`,
//! `body.stmt[2]`.
//!
//! | Part | Is |
//! |---|---|
//! | `@why`, `@guard[1]` | a note; with a number, from 0, where it has several of that name |
//! | `guard[i]` `pre[i]` `post[i]` `case[i]` `given[i]` | a clause of the notes `@guard`, `@pre`, `@post`, a row of `@cases`, an item of `@given` |
//! | `param[name]` | a parameter, also a field of a record |
//! | `body` | all that follows the `=` |
//! | `body.stmt[i]` | a statement |
//! | `body.arm[i]` | an arm of a `match` |
//! | `body.stmt[i].stmt[j]`, `.then.stmt[j]`, `.else.stmt[j]`, `.arm[j]` | what stands in the block, a branch or the `match` of a statement; `.else.then` is the branch of an `else if` |

use super::tree::File;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{Arg, Block, Body, Decl, Else, IfStmt, Match, Stmt, StmtKind, Tail, Value};
use spec_lang_syntax::token::Punct;

/// What a part is, which says what a text in its place must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Note,
    /// One of the values between the brackets of a note.
    Arg,
    Param,
    Body,
    Stmt,
    Arm,
}

#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) span: Span,
}

/// Parts of one kind beside each other, where another can join them.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// `guard`, `param`, `body.stmt[2].then`.
    pub(crate) name: String,
    pub(crate) kind: Kind,
    /// Before the bracket that closes it.
    pub(crate) end: u32,
    /// The last of them.
    pub(crate) last: Option<Span>,
}

/// Every part of a declaration, in the order of the text, one that stands in another after it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Parts {
    pub(crate) parts: Vec<Part>,
    pub(crate) rows: Vec<Row>,
}

/// The notes whose values are parts, and what a value is called.
const VALUES: [(&str, &str); 5] =
    [("guard", "guard"), ("pre", "pre"), ("post", "post"), ("cases", "case"), ("given", "given")];

/// The note a row of values stands in: `cases` for `case`.
pub(crate) fn note_of(row: &str) -> Option<&'static str> {
    VALUES.iter().find(|(_, value)| *value == row).map(|(note, _)| *note)
}

impl Parts {
    pub(crate) fn of(file: &File, d: &Decl) -> Parts {
        let mut p = Parts::default();
        p.notes(d);
        if let Some(params) = &d.params {
            for x in params {
                p.part(format!("param[{}]", x.name.name), Kind::Param, x.span);
            }
            let before = params.last().or(d.generics.iter().flatten().last()).map_or(d.name.span, |x| x.span);
            let end = file.next(before.hi, Punct::RParen).map_or(before.hi, |t| t.lo);
            p.row("param", Kind::Param, end, params.iter().map(|x| x.span));
        }
        if let Tail::Body(body) = &d.tail {
            p.body(body, d);
        }
        p.parts.sort_by_key(|x| (x.span.lo, std::cmp::Reverse(x.span.hi)));
        p
    }

    /// The note that has the value `i` and no other.
    pub(crate) fn alone_in(&self, i: usize) -> Option<Span> {
        let value = self.parts.get(i).filter(|p| p.kind == Kind::Arg)?.span;
        let holds = |note: Span, x: Span| note.lo <= x.lo && x.hi <= note.hi;
        let note = self.parts.iter().find(|p| p.kind == Kind::Note && holds(p.span, value))?.span;
        let values = self.parts.iter().filter(|p| p.kind == Kind::Arg && holds(note, p.span));
        (values.count() == 1).then_some(note)
    }

    fn part(&mut self, name: String, kind: Kind, span: Span) {
        self.parts.push(Part { name, kind, span });
    }

    fn row(&mut self, name: &str, kind: Kind, end: u32, items: impl Iterator<Item = Span>) {
        let last = items.last();
        match self.rows.iter_mut().find(|r| r.name == name) {
            // The next `@guard` goes on with the row of the one before.
            Some(row) => (row.end, row.last) = (end, last.or(row.last)),
            None => self.rows.push(Row { name: name.to_string(), kind, end, last }),
        }
    }

    fn notes(&mut self, d: &Decl) {
        let names: Vec<String> = d.notes.iter().map(|n| n.path.dotted()).collect();
        for (i, (n, name)) in d.notes.iter().zip(&names).enumerate() {
            let several = names.iter().filter(|x| *x == name).count() > 1;
            let nth = names[..i].iter().filter(|x| *x == name).count();
            let number = if several { format!("[{nth}]") } else { String::new() };
            self.part(format!("@{name}{number}"), Kind::Note, n.span);
            if let Some((_, value)) = VALUES.iter().find(|(note, _)| note == name)
                && let Some(args) = &n.args
            {
                self.values(value, args, n.span.hi - 1);
            }
        }
    }

    fn values(&mut self, name: &str, args: &[Arg], end: u32) {
        let from = self.parts.iter().filter(|p| p.name.starts_with(&format!("{name}["))).count();
        for (i, a) in (from..).zip(args) {
            self.part(format!("{name}[{i}]"), Kind::Arg, a.span);
        }
        self.row(name, Kind::Arg, end, args.iter().map(|a| a.span));
    }

    fn body(&mut self, body: &Body, d: &Decl) {
        match body {
            Body::Value(value) => {
                let end = match value {
                    // Its `;`, which is not of the expression.
                    Value::Expr(_) => d.span.hi,
                    Value::Block(_) | Value::Match(_) => value.span().hi,
                };
                self.part("body".into(), Kind::Body, Span { hi: end, ..value.span() });
                self.value("body", value);
            }
            Body::Machine(b) => self.block("body", b),
            Body::Foreign { .. } => {}
        }
    }

    fn value(&mut self, at: &str, value: &Value) {
        match value {
            Value::Expr(_) => {}
            Value::Block(b) => self.block(at, b),
            Value::Match(m) => self.arms(at, m),
        }
    }

    fn block(&mut self, at: &str, b: &Block) {
        for (i, s) in b.stmts.iter().enumerate() {
            let name = format!("{at}.stmt[{i}]");
            self.part(name.clone(), Kind::Stmt, s.span);
            self.stmt(&name, s);
        }
        self.row(at, Kind::Stmt, b.span.hi - 1, b.stmts.iter().map(|s| s.span));
    }

    fn arms(&mut self, at: &str, m: &Match) {
        for (i, a) in m.arms.iter().enumerate() {
            let name = format!("{at}.arm[{i}]");
            self.part(name.clone(), Kind::Arm, a.span);
            self.value(&name, &a.value);
        }
        self.row(at, Kind::Arm, m.span.hi - 1, m.arms.iter().map(|a| a.span));
    }

    fn stmt(&mut self, at: &str, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { value, .. } | StmtKind::Assign { value, .. } | StmtKind::Return(Some(value)) => {
                self.value(at, value);
            }
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => self.block(at, body),
            StmtKind::If(s) => self.branches(at, s),
            StmtKind::Match(m) => self.arms(at, m),
            StmtKind::Return(None) | StmtKind::Assert(_) | StmtKind::Expr(_) => {}
        }
    }

    fn branches(&mut self, at: &str, s: &IfStmt) {
        self.block(&format!("{at}.then"), &s.then);
        let other = format!("{at}.else");
        match &s.els {
            Some(Else::Block(b)) => self.block(&other, b),
            Some(Else::If(next)) => self.branches(&other, next),
            None => {}
        }
    }
}
