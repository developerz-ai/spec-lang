//! Questions as Rust asks them: comparisons in a row, `and`, `or`, `not`, a value or another in its place.

use crate::code::{Code, Fx, before, caught, without_parens};
use spec_lang_lir::node::{Expr, ExprKind, Logic, Stmt, StmtKind};
use spec_lang_lir::{LTy, Prim};

/// A question of a local against a fixed whole number or text, `n < 5` or `5 > n`: the local, how it must be, the other.
fn bound(text: &str) -> Option<(&str, &str, &str)> {
    let signs = [("<=", ">="), (">=", "<="), ("<", ">"), (">", "<")];
    let (a, op, turned, b) = signs.iter().find_map(|(op, turned)| {
        let (a, b) = text.split_once(&format!(" {op} "))?;
        Some((a, *op, *turned, b))
    })?;
    let inside = |t: &str| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let fixed = |t: &str| {
        let t = t.strip_prefix('-').unwrap_or(t);
        let constant = t.starts_with(|c: char| c.is_ascii_uppercase()) && !t.contains(|c: char| c.is_ascii_lowercase());
        let quoted = matches!(syn::parse_str(t), Ok(syn::Expr::Lit(l)) if matches!(l.lit, syn::Lit::Str(_)));
        quoted || inside(t) && (constant || t.starts_with(|c: char| c.is_ascii_digit()))
    };
    let local = |t: &str| inside(t) && t.starts_with(|c: char| c.is_ascii_lowercase());
    if local(a) && fixed(b) { Some((a, op, b)) } else { (fixed(a) && local(b)).then_some((b, turned, a)) }
}

/// `n >= 1 && n <= 5` is `(1..=5).contains(&n)`, and `n < 1 || n > 5` is not.
fn between(sign: &str, l: &str, r: &str) -> Option<String> {
    let ((n, a, lo), (same, b, hi)) = (bound(l)?, bound(r)?);
    if n != same {
        return None;
    }
    match (sign, a, b) {
        ("&&", ">=", "<") => Some(format!("({lo}..{hi}).contains(&{n})")),
        ("&&", ">=", "<=") => Some(format!("({lo}..={hi}).contains(&{n})")),
        ("||", "<", ">=") => Some(format!("!({lo}..{hi}).contains(&{n})")),
        ("||", "<", ">") => Some(format!("!({lo}..={hi}).contains(&{n})")),
        _ => None,
    }
}

/// The text beside `&&` or `||`: a comparison, a `!` and more of the same sign stand there as they are.
fn beside(c: &Code, sign: &str) -> String {
    let as_it_is = |e: syn::Expr| match e {
        syn::Expr::Binary(b) => match b.op {
            syn::BinOp::And(_) => sign == "&&",
            syn::BinOp::Or(_) => sign == "||",
            op => compares(op),
        },
        syn::Expr::Unary(u) => matches!(u.op, syn::UnOp::Not(_)),
        _ => false,
    };
    // A record in braces would be taken for the block of an `if`.
    if !c.text.contains('{') && syn::parse_str(&c.text).is_ok_and(as_it_is) { c.text.clone() } else { c.operand() }
}

fn compares(op: syn::BinOp) -> bool {
    use syn::BinOp::{Eq, Ge, Gt, Le, Lt, Ne};
    matches!(op, Eq(_) | Ne(_) | Lt(_) | Le(_) | Gt(_) | Ge(_))
}

/// `l && r` or `l || r`, two questions of where one local lies as one.
fn joined(sign: &str, l: &Code, r: &Code) -> Code {
    let (left, right) = (before(beside(l, sign)), beside(r, sign));
    let with = format!(" {sign} ");
    let (others, last) = left.rsplit_once(&with).map_or((None, left.as_str()), |(b, last)| (Some(b), last));
    let one = between(sign, last, &right).or_else(|| between(sign, &right, last));
    let (text, one) = match (others, one) {
        (Some(others), Some(one)) => (format!("{others}{with}{one}"), false),
        (None, Some(one)) => (one, true),
        (_, None) => (format!("{left}{with}{right}"), false),
    };
    let atomic = one && !text.starts_with('!');
    Code { pre: l.pre.clone(), atomic, ..Code::op(text) }.with(&[l, r])
}

/// Whether `x`, as it is written, or a part of it is an Option or a list that holds nothing: that does not say of what type.
fn holds_nothing(x: &Expr) -> bool {
    match &x.kind {
        ExprKind::None => true,
        ExprKind::Some(x) => holds_nothing(x),
        ExprKind::List(xs) => xs.is_empty() || xs.iter().any(holds_nothing),
        ExprKind::SetOf(xs) | ExprKind::Tuple(xs) => xs.iter().any(holds_nothing),
        ExprKind::MapOf(pairs) => pairs.iter().any(|(k, v)| holds_nothing(k) || holds_nothing(v)),
        ExprKind::If { then, els, .. } => holds_nothing(then) && holds_nothing(els),
        ExprKind::Else { value, fallback, .. } => holds_nothing(value) && holds_nothing(fallback),
        _ => false,
    }
}

/// The value of `found`, an `Option`, or `other`.
pub fn or(found: &str, other: &str) -> Code {
    let empty = ["Vec::<", "BTreeSet::<", "BTreeMap::<"].iter().any(|t| other.starts_with(t))
        && other.strip_suffix(">::new()").is_some_and(|t| !t.contains('('));
    if empty || ["0", "false", "String::from(\"\")"].contains(&other) {
        return Code::val(format!("{found}.unwrap_or_default()"));
    }
    if other == "()" || other.chars().all(|c| c.is_ascii_alphanumeric() || "_:-".contains(c)) {
        return Code::val(format!("{found}.unwrap_or({other})"));
    }
    Code::val(format!("match {found} {{ Some(x) => x, None => {other} }}"))
}

/// The answer that a statement, or the statements of a branch, give back at once: `return true;`.
fn answer(stmts: &[Stmt]) -> Option<bool> {
    match stmts {
        [Stmt { kind: StmtKind::Return(Some(Expr { kind: ExprKind::Bool(b), ty: LTy::Bool, .. })), .. }] => Some(*b),
        _ => None,
    }
}

impl Fx<'_, '_> {
    /// `a && b && c`.
    pub fn all(&mut self, asked: &[&Expr]) -> Code {
        let mut all =
            asked.iter().enumerate().map(|(i, x)| if i == 0 { self.value(x) } else { self.value(x).sealed() });
        let first = all.next().unwrap_or_else(|| Code::val("true"));
        all.fold(first, |l, r| joined("&&", &l, &r))
    }

    pub fn logic(&mut self, op: Logic, left: &Expr, right: &Expr) -> Code {
        let l = if op == Logic::Implies { self.not(left) } else { self.value(left) };
        let r = self.value(right).sealed();
        joined(if op == Logic::And { "&&" } else { "||" }, &l, &r)
    }

    /// `!x`, or the comparison that says so: `a >= b` of `a < b`.
    pub fn not(&mut self, x: &Expr) -> Code {
        let c = self.value(x);
        crate::prim::not(&c)
    }

    pub fn if_(&mut self, cond: &Expr, then: &Expr, els: &Expr) -> Code {
        match (&then.kind, &els.kind) {
            (ExprKind::Bool(true), ExprKind::Bool(false)) => return self.value(cond),
            (ExprKind::Bool(false), ExprKind::Bool(true)) => return self.not(cond),
            (_, ExprKind::Bool(false)) => return self.logic(Logic::And, cond, then),
            (ExprKind::Bool(true), _) => return self.logic(Logic::Or, cond, els),
            _ => {}
        }
        let (c, t, f) = (self.condition(cond), self.value(then), self.value(els));
        let text = format!("if {} {{ {} }} else {{ {} }}", c.text, t.seal(), f.seal());
        Code { pre: c.pre.clone(), ..Code::op(text) }.with(&[&c, &t, &f])
    }

    /// What stands behind `if`: no block, which is bound before it.
    pub fn condition(&mut self, cond: &Expr) -> Code {
        let c = self.value(cond);
        self.bound(c)
    }

    pub fn opposite(&mut self, cond: &Expr) -> Code {
        let c = self.not(cond);
        self.bound(c)
    }

    fn bound(&mut self, mut c: Code) -> Code {
        if c.text.starts_with('{') {
            let asked = self.tmp();
            c.pre.push(format!("let {asked} = {};", c.text));
            c.text = asked;
        }
        c.text = without_parens(&c.text).to_string();
        c
    }

    /// `if c { return true; } return false;` gives `c`, when these statements are that.
    pub fn answered(&mut self, stmts: &[Stmt]) -> Option<Code> {
        let (Stmt { kind: StmtKind::If { cond, then, els }, .. }, rest) = stmts.split_first()? else { return None };
        let other = els.as_ref().map_or(rest, |b| &b.stmts);
        match (answer(&then.stmts)?, answer(other)?) {
            (true, false) => Some(self.value(cond)),
            (false, true) => Some(self.not(cond)),
            _ => None,
        }
    }

    /// One link: the primitive itself. More: each right side is asked only while the links before it held.
    pub fn compare(&mut self, first: &Expr, links: &[(Prim, Expr)]) -> Code {
        // Each side says of what type the other is, but of one that holds nothing.
        let is_told = !(holds_nothing(first) && links.iter().any(|(_, x)| holds_nothing(x)));
        self.placed(is_told, |f| f.compared(first, links))
    }

    fn compared(&mut self, first: &Expr, links: &[(Prim, Expr)]) -> Code {
        if let [(op, right)] = links {
            if !op.is_containment() {
                return self.prim(*op, &[first.clone(), right.clone()], false, &LTy::Bool);
            }
            // `x in xs` prints as `xs.contains(x)`, yet `x` runs first. Where that shows, both are bound in order below.
            let shows = |c: Code| c.fail || c.m;
            if !(shows(self.value(first)) && shows(self.value(right))) {
                return self.prim(*op, &[right.clone(), first.clone()], false, &LTy::Bool);
            }
        }
        if let Some(c) = self.in_a_row(first, links) {
            return c;
        }
        let l = self.value(first);
        let lt = self.tmp();
        let mut pre = l.pre.clone();
        pre.push(format!("let {lt} = {};", l.text));
        let mut left = (lt, first.ty.clone());
        let mut conds = Vec::new();
        let mut m = l.m;
        for (op, right) in links {
            let r = self.value(right);
            let rt = self.tmp();
            let mut inner = r.pre.clone();
            inner.push(format!("let {rt} = {};", r.text));
            let lhs = Code { place: true, copy: self.cx.copy(&left.1), ..Code::lit(left.0.clone()) };
            let rhs = Code { place: true, copy: self.cx.copy(&right.ty), ..Code::lit(rt.clone()) };
            let (a, b) = if op.is_containment() {
                ((rhs, right.ty.clone()), (lhs, left.1.clone()))
            } else {
                ((lhs, left.1.clone()), (rhs, right.ty.clone()))
            };
            let held = self.prim_on(*op, vec![a, b], &LTy::Bool);
            m |= r.m || held.m;
            conds.push((inner, held.seal()));
            left = (rt, right.ty.clone());
        }
        // a && { let r2 = ..; op(r1, r2) } && ...: built from the last link outwards.
        let mut text = String::new();
        for (i, (inner, held)) in conds.iter().enumerate().rev() {
            text = if i + 1 == conds.len() {
                format!("{{ {} {held} }}", inner.join(" "))
            } else {
                format!("{{ {} {held} && {text} }}", inner.join(" "))
            };
        }
        Code { pre, text, atomic: true, m, fail: true, ..Code::default() }
    }

    /// `a <= n < b` as `a <= n && n < b`, when what stands between two others can be read twice.
    fn in_a_row(&mut self, first: &Expr, links: &[(Prim, Expr)]) -> Option<Code> {
        let (_, inner) = links.split_last()?;
        if links.iter().any(|(op, _)| op.is_containment()) {
            return None;
        }
        let of_size = |t: &str| Some(!t.strip_prefix("rt::int::count(")?.strip_suffix(".len())")?.contains('('));
        let size = |t: &str| of_size(t) == Some(true);
        let twice = |c: &Code| c.pre.is_empty() && !c.fail && (c.simple || c.place || size(&c.text));
        if !inner.iter().all(|(_, e)| twice(&self.expr(e))) {
            return None;
        }
        let mut left = first;
        let mut all: Option<Code> = None;
        for (op, right) in links {
            let one = self.prim(*op, &[left.clone(), right.clone()], false, &LTy::Bool);
            all = Some(match all {
                Some(before) => joined("&&", &before, &one.sealed()),
                None => one,
            });
            left = right;
        }
        all
    }

    pub fn else_(&mut self, value: &Expr, fallback: &Expr, unwrap: bool) -> Code {
        let v = self.value(value);
        let f = self.value(fallback);
        let is_opt = unwrap && matches!(value.ty, LTy::Option(_));
        // What cannot be refused may still stop, and then nothing takes its place.
        let fails = v.fail && self.cx.facts.expr(value).can_fail();
        if !fails && !is_opt {
            return v;
        }
        let other = f.seal();
        let c = match (fails, is_opt) {
            (false, true) => Code::val(format!("match {} {{ Opt::Some(x) => x, Opt::None => {other} }}", v.seal())),
            (true, true) => {
                Code::val(format!("match rt::handled({})? {{ Some(Opt::Some(x)) => x, _ => {other} }}", caught(&v)))
            }
            _ => match self.found(value) {
                Some(found) => or(&found, &other),
                None => or(&format!("rt::handled({})?", caught(&v)), &other),
            },
        };
        c.failing().with(&[&v, &f])
    }
}
