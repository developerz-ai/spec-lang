//! What could be written wrong in a `fn`, a `rule`, a `flow` or the `@access` of a `state`.

use crate::walk::{self, Node};
use crate::{Mutant, Op};
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{
    self as ir, Brand, Callee, DeclRef, FnId, Mode, NameTarget, Program, RowOp, RowOps, Ty, TypeDef, Who,
};
use spec_lang_syntax::ast::{Arg, BinOp, Body, CmpOp, Decl, Expr, ExprKind, Stmt, StmtKind, Tail, UnOp};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::TokenKind;
use spec_lang_syntax::{FileId, Span};
use std::collections::BTreeSet;

/// Methods that take the same and give the same kind of thing.
const LIKE: [(&str, &str); 4] = [("all", "any"), ("min", "max"), ("first", "last"), ("before", "after")];

/// The mutants of `d`, in the order of its text; none for what is no `fn` or `rule` with a body of the language.
pub fn changes(p: &Program, d: DeclRef) -> Vec<Mutant> {
    let Some(decl) = p.ast_of(d) else { return Vec::new() };
    let mut out = Changes { p, d, out: Vec::new() };
    match d {
        DeclRef::Fn(_) | DeclRef::Rule(_) => {}
        DeclRef::Flow(_) => {
            out.edges(decl);
            return out.out;
        }
        DeclRef::State(_) => {
            out.grants(decl);
            return out.out;
        }
        _ => return Vec::new(),
    }
    out.clauses(decl, "access");
    out.clauses(decl, "guard");
    if let Tail::Body(Body::Value(body)) = &decl.tail {
        walk::value(body, &mut |node| out.node(node));
    }
    out.out
}

/// The changes of `d` that could mend it: one sign, number, name or order for another, and a clause that keeps two
/// arguments apart. A guard, a side of a condition
/// or a statement is never taken away: that turns a check green by doing less. Who may call is not changed at all, in the
/// clause that asks or in a `fn` it comes to: the one who answers for it says so.
pub fn repairs(p: &Program, d: DeclRef) -> Vec<Mutant> {
    if let DeclRef::Fn(f) = d
        && tell_who(p).contains(&f)
    {
        return Vec::new();
    }
    let notes = p.ast_of(d).into_iter().flat_map(|decl| &decl.notes);
    let access: Vec<Span> = notes.filter(|n| n.path.dotted() == "access").map(|n| n.span).collect();
    let says_who = |m: &Mutant| access.iter().any(|at| at.lo < m.span.hi && m.span.lo < at.hi);
    let mut out = Vec::new();
    for m in changes(p, d).into_iter().filter(|m| !says_who(m)) {
        match m.op {
            Op::Number => out.extend(one_less(m.was(p)).map(|text| Mutant { text, ..m.clone() })),
            Op::Arithmetic => {
                let third = ["+", "-", "*"].into_iter().find(|sign| *sign != m.was(p) && *sign != m.text);
                out.extend(third.map(|sign| Mutant { text: sign.into(), ..m.clone() }));
            }
            _ => {}
        }
        let keeps = match m.op {
            Op::GuardGone | Op::StatementGone | Op::EdgeGone | Op::Grant => false,
            Op::Text | Op::Denial | Op::Constant | Op::Function => false,
            // `a and b` for `a or b`, not one side alone.
            Op::Logic => matches!(m.text.as_str(), "and" | "or"),
            _ => true,
        };
        if keeps {
            out.push(m);
        }
    }
    out.extend(not_the_same(p, d));
    out
}

/// `@guard(from != to else SameCard)`, first of what a rule asks, where two of its parameters are of one type and
/// nothing asks that yet: who writes a rule about two things thinks of two.
fn not_the_same(p: &Program, d: DeclRef) -> Option<Mutant> {
    let DeclRef::Rule(r) = d else { return None };
    let (rule, decl) = (p.rule(r), p.ast_of(d)?);
    let values: Vec<_> = rule.params.iter().filter(|x| x.mode == Mode::Val).collect();
    let pairs = values.iter().enumerate().flat_map(|(i, a)| values[i + 1..].iter().map(move |b| (*a, *b)));
    let (a, b) = pairs.into_iter().find(|(a, b)| a.ty == b.ty && matches!(a.ty, Ty::Named(..) | Ty::Id(_)))?;
    let mut is_asked = false;
    for clause in &rule.guards {
        walk_expr(p, &clause.cond, &mut |e| {
            if let ir::ExprKind::Compare(first, rest) = &e.kind
                && let (ir::ExprKind::Local(x), [(CmpOp::Ne | CmpOp::Eq, y)]) = (&first.kind, &rest[..])
                && let ir::ExprKind::Local(y) = &y.kind
            {
                is_asked |= [*x, *y] == [a.name, b.name] || [*x, *y] == [b.name, a.name];
            }
        });
    }
    let of = match &a.ty {
        Ty::Named(ty, _) => p.ty(*ty).info.name.as_str(),
        Ty::Id(Brand::Type(ty)) => p.ty(*ty).info.name.as_str(),
        Ty::Id(Brand::Name(name)) => name,
        _ => "",
    };
    let clause = format!("@guard({} != {} else Same{of})", a.name, b.name);
    let first = decl.notes.iter().find(|n| n.path.dotted() == "guard").map(|n| n.span);
    let (at, text) = match (first, decl.notes.last()) {
        (Some(guard), _) => (Span { hi: guard.lo, ..guard }, format!("{clause}\n")),
        (None, Some(note)) => (Span { lo: note.span.hi, ..note.span }, format!("\n{clause}")),
        (None, None) => (Span { hi: decl.span.lo, ..decl.span }, format!("{clause}\n")),
    };
    (!is_asked).then_some(Mutant { op: Op::GuardNew, decl: d, span: at, text })
}

/// The `fn`s that a clause of `@access`, one on a state too, or the `by:` of an `@edge` comes to.
fn tell_who(p: &Program) -> BTreeSet<FnId> {
    fn called<'a>(p: &'a Program, e: &'a spec_lang_ir::Expr, out: &mut Vec<FnId>) {
        walk_expr(p, e, &mut |x| {
            if let spec_lang_ir::ExprKind::Call { callee: Callee::Fn(f), .. } = &x.kind {
                out.push(*f);
            }
        });
    }
    let mut todo: Vec<FnId> = p.flows.iter().flat_map(|f| &f.edges).filter_map(|e| Some(e.by?.f)).collect();
    let grants = p.states.iter().flat_map(|s| &s.access);
    todo.extend(grants.filter_map(|g| if let Who::Subject(s) = g.who { Some(s.f) } else { None }));
    let clauses = p.rules.iter().flat_map(|r| &r.access).chain(p.fns.iter().flat_map(|f| &f.access));
    clauses.for_each(|g| called(p, &g.cond, &mut todo));
    let mut found = BTreeSet::new();
    while let Some(f) = todo.pop() {
        if found.insert(f) {
            exprs_of(p, DeclRef::Fn(f)).into_iter().for_each(|e| called(p, e, &mut todo));
        }
    }
    found
}

fn one_less(number: &str) -> Option<String> {
    another(number, |n| n.checked_sub(1).filter(|n| *n >= 0))
}

/// Another number with the unit this one has. `1.5` and `0xff` are no count.
fn another(number: &str, of: impl Fn(i128) -> Option<i128>) -> Option<String> {
    let digits = number.find(|c: char| !c.is_ascii_digit() && c != '_').unwrap_or(number.len());
    let (count, unit) = number.split_at(digits);
    let new = of(count.replace('_', "").parse().ok()?)?;
    (!unit.starts_with(['.', 'x', 'b'])).then(|| format!("{new}{unit}"))
}

struct Changes<'p> {
    p: &'p Program,
    d: DeclRef,
    out: Vec<Mutant>,
}

impl<'p> Changes<'p> {
    fn put(&mut self, op: Op, span: Span, text: impl Into<String>) {
        self.out.push(Mutant { op, decl: self.d, span, text: text.into() });
    }

    fn text(&self, e: &Expr) -> &'p str {
        self.p.snippet(e.span)
    }

    /// The clauses of `@guard` or `@access` are asked in their order, and the first that refuses says why.
    fn clauses(&mut self, decl: &Decl, note: &str) {
        let notes = decl.notes.iter().filter(|n| n.path.dotted() == note);
        let clauses: Vec<&Arg> = notes.flat_map(|n| n.args.iter().flatten()).collect();
        for (i, clause) in clauses.iter().enumerate() {
            let cond = if let ExprKind::Else(cond, _) = &clause.value.kind { cond } else { &clause.value };
            if self.text(cond) != "true" {
                self.put(Op::GuardGone, cond.span, "true");
            }
            self.negated(cond);
            walk::expr(cond, &mut |node| self.node(node));
            if let Some(next) = clauses.get(i + 1) {
                let between = Span::new(clause.span.file, clause.span.hi, next.span.lo);
                let turned = [self.p.snippet(next.span), self.p.snippet(between), self.p.snippet(clause.span)];
                // Clauses of two notes have the end of one between them, which is a text like any other here.
                self.put(Op::GuardOrder, clause.span.to(next.span), turned.concat());
            }
        }
    }

    /// What each may do with a row: everything, or no more than read it.
    fn grants(&mut self, state: &Decl) {
        let notes = state.notes.iter().filter(|n| n.path.dotted() == "access");
        for clause in notes.flat_map(|n| n.args.iter().flatten()) {
            let ExprKind::Arrow(_, what) = &clause.value.kind else { continue };
            let may = match &what.kind {
                ExprKind::Group { args, .. } => args.iter().map(|a| &a.value).collect(),
                _ => vec![&**what],
            };
            let may = may.into_iter().filter_map(|e| RowOps::named(e.as_name()?)).fold(RowOps::default(), RowOps::and);
            if may != RowOps::ALL {
                self.put(Op::Grant, what.span, "all");
            }
            if [RowOp::Create, RowOp::Update, RowOp::Remove].into_iter().any(|op| may.allows(op)) {
                self.put(Op::Grant, what.span, "read");
            }
            if may.read {
                self.put(Op::Grant, what.span, "write");
            }
        }
    }

    /// Each move of a flow, who may make it, and when it is made by itself.
    fn edges(&mut self, flow: &Decl) {
        for edge in flow.notes.iter().filter(|n| n.path.dotted() == "edge") {
            self.put(Op::EdgeGone, edge.span, "");
            let args = edge.args.as_deref().unwrap_or(&[]);
            for after in args.iter().filter(|a| a.name.as_ref().is_some_and(|n| n.name == "after")) {
                if let ExprKind::Num(n) = &after.value.kind
                    && let Some(more) = another(n, |n| n.checked_add(1))
                {
                    self.put(Op::Number, after.value.span, more);
                }
            }
            for (before, by) in args.iter().zip(args.iter().skip(1)) {
                if by.name.as_ref().is_some_and(|n| n.name == "by") {
                    self.put(Op::GuardGone, Span::new(by.span.file, before.span.hi, by.span.hi), "");
                }
            }
        }
    }

    fn node(&mut self, node: Node<'_>) {
        match node {
            Node::Expr(e) => self.expr(e),
            Node::Stmt { stmt, last } => self.stmt(stmt, last),
        }
    }

    fn stmt(&mut self, s: &Stmt, last: bool) {
        let can_go = match &s.kind {
            // What it binds would be missing below.
            StmtKind::Let { .. } | StmtKind::Match(_) => false,
            StmtKind::Return(_) => !last,
            _ => true,
        };
        if can_go {
            self.put(Op::StatementGone, s.span, "");
        }
        if let StmtKind::If(i) = &s.kind {
            self.negated(&i.cond);
        }
    }

    /// The opposite of a condition, where changing its one comparison or taking its `not` away does not say it.
    fn negated(&mut self, cond: &Expr) {
        let said = matches!(&cond.kind, ExprKind::Compare(_, rest) if rest.len() == 1)
            || matches!(cond.kind, ExprKind::Unary(UnOp::Not, _));
        if !said {
            self.put(Op::Negate, cond.span, format!("not ({})", self.text(cond)));
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Compare(first, rest) => {
                let mut left = &**first;
                for (op, right) in rest {
                    self.comparison(e, left, *op, right);
                    left = right;
                }
            }
            ExprKind::Binary(op, a, b) => self.binary(e, *op, a, b),
            // Where `not a` stands `a` can too.
            ExprKind::Unary(UnOp::Not, of) => self.put(Op::Negate, e.span, self.text(of)),
            ExprKind::Num(n) => {
                if let Some(more) = another(n, |n| n.checked_add(1)) {
                    self.put(Op::Number, e.span, more);
                }
            }
            ExprKind::Text(t) => self.put(Op::Text, e.span, if t.raw.is_empty() { "\"?\"" } else { "\"\"" }),
            ExprKind::Name(name) if name == "true" => self.put(Op::Bool, e.span, "false"),
            ExprKind::Name(name) if name == "false" => self.put(Op::Bool, e.span, "true"),
            ExprKind::Name(_) => self.variant(e.span),
            ExprKind::Field(_, name) => self.variant(name.span),
            ExprKind::Cond(cond, ..) => self.negated(cond),
            ExprKind::Call(callee, args) => self.call(callee, args),
            _ => {}
        }
    }

    /// Put `new` in place of the one word or sign between two operands.
    fn operator(&mut self, op: Op, left: &Expr, right: &Expr, new: &str) {
        let gap = Span::new(left.span.file, left.span.hi, right.span.lo);
        let tokens = lex(FileId(0), self.p.snippet(gap));
        let mut signs = tokens.iter().filter(|t| matches!(t.kind, TokenKind::Word | TokenKind::Punct(_)));
        if let (Some(sign), None) = (signs.next(), signs.next()) {
            self.put(op, Span::new(gap.file, gap.lo + sign.span.lo, gap.lo + sign.span.hi), new);
        }
    }

    fn comparison(&mut self, whole: &Expr, left: &Expr, op: CmpOp, right: &Expr) {
        let (edge, opposite) = match op {
            CmpOp::Eq => (None, "!="),
            CmpOp::Ne => (None, "=="),
            CmpOp::Lt => (Some("<="), ">="),
            CmpOp::Le => (Some("<"), ">"),
            CmpOp::Gt => (Some(">="), "<="),
            CmpOp::Ge => (Some(">"), "<"),
            CmpOp::In => return self.put(Op::Negate, whole.span, format!("(not ({}))", self.text(whole))),
        };
        if let Some(edge) = edge {
            self.operator(Op::Edge, left, right, edge);
        }
        self.operator(Op::Negate, left, right, opposite);
    }

    fn binary(&mut self, e: &Expr, op: BinOp, a: &Expr, b: &Expr) {
        let (kind, new) = match op {
            BinOp::Add => (Op::Arithmetic, "-"),
            BinOp::Sub | BinOp::Mul => (Op::Arithmetic, "+"),
            BinOp::And => (Op::Logic, "or"),
            BinOp::Or | BinOp::Implies => (Op::Logic, "and"),
            BinOp::RangeIncl => (Op::Range, "..<"),
            BinOp::RangeExcl => (Op::Range, "..="),
            _ => return,
        };
        self.operator(kind, a, b, new);
        if matches!(op, BinOp::And | BinOp::Or) {
            [a, b].into_iter().for_each(|side| self.put(Op::Logic, e.span, format!("({})", self.text(side))));
        }
    }

    /// The next variant of the type that carries as little as this one.
    fn variant(&mut self, word: Span) {
        let Some(NameTarget::Variant(ty, tag)) = self.p.name_at(word.file, word.lo).map(|n| n.to) else {
            return;
        };
        let TypeDef::Sum(of) = &self.p.ty(ty).def else { return };
        let tag = tag as usize;
        if of.get(tag).is_none_or(|v| !v.fields.is_empty()) {
            return;
        }
        let others = of.iter().enumerate().filter(|(i, v)| *i != tag && v.fields.is_empty());
        let next = others.clone().find(|(i, _)| *i > tag).or_else(|| others.clone().next());
        if let Some((_, next)) = next {
            self.put(Op::Variant, word, &next.name);
        }
    }

    /// The next function of the same module that takes and gives the same: `subtract` for `add`.
    fn function(&mut self, callee: &Expr) {
        let word = match &callee.kind {
            ExprKind::Name(_) => callee.span,
            ExprKind::Field(_, name) => name.span,
            _ => return,
        };
        let to = self.p.name_at(word.file, word.lo).map(|n| n.to);
        let Some(NameTarget::Decl(DeclRef::Fn(f))) = to else { return };
        let (p, was) = (self.p, self.p.func(f));
        let is_like = |g: &FnId| {
            let other = p.func(*g);
            // Another one here would call itself for ever, or be what is written; from outside only a `pub` one is seen.
            let is_seen = other.info.is_pub || p.info(self.d).module == other.info.module;
            let can_stand = *g != f && DeclRef::Fn(*g) != self.d && is_seen;
            let params = |of: &ir::FnDecl| of.params.iter().map(|x| (x.name, x.ty.clone())).collect::<Vec<_>>();
            can_stand && other.generics.is_empty() && other.result == was.result && params(other) == params(was)
        };
        let own =
            p.module(was.info.module).decls.iter().filter_map(|d| if let DeclRef::Fn(g) = d { Some(*g) } else { None });
        let own: Vec<FnId> = own.filter(is_like).collect();
        // By a name that a `use` brings alone, no other can be called.
        let is_near = |g: &&FnId| p.name_in(p.info(self.d).module, DeclRef::Fn(**g)).is_some();
        let next = own.iter().filter(is_near).find(|g| **g > f).or_else(|| own.iter().find(is_near));
        if let Some(next) = next {
            self.put(Op::Function, word, &p.func(*next).info.name);
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) {
        if let ExprKind::Field(_, method) = &callee.kind {
            let like = LIKE.iter().find_map(|(a, b)| match method.name.as_str() {
                name if name == *a => Some(*b),
                name if name == *b => Some(*a),
                _ => None,
            });
            if let Some(like) = like {
                self.put(Op::Method, method.span, like);
            }
        }
        self.function(callee);
        if let [a, b] = args
            && a.name.is_none()
            && b.name.is_none()
            && self.text(&a.value) != self.text(&b.value)
        {
            let between = Span::new(a.span.file, a.span.hi, b.span.lo);
            let turned = [self.p.snippet(b.span), self.p.snippet(between), self.p.snippet(a.span)];
            self.put(Op::Arguments, a.span.to(b.span), turned.concat());
        }
    }
}
