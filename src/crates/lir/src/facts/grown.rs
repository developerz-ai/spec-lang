//! Which `var`s own the list, set or map that they hold while statements change it. A printer whose language changes a
//! collection in place may do so there, `xs.push(x)` as it is written, where it else makes another one for each change:
//! ten thousand of them would copy fifty million items.

use super::LastReads;
use crate::node::*;
use crate::prim::Prim;
use crate::program::{Lir, TypeDef};
use crate::ty::{DTy, LTy};
use crate::walk;
use std::collections::HashMap;

/// The `var`s of a program that own what they hold.
#[derive(Debug)]
pub struct Grown {
    /// By the address of its `let`: the program is borrowed, so nothing in it can move or go.
    vars: HashMap<*const Stmt, Owner>,
    /// The statements that change what one of them holds.
    #[cfg(test)]
    changes: std::collections::HashSet<*const Stmt>,
}

/// How a `var` holds its own collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    /// Its first value may be somebody else's too, so the `var` begins with a copy of it.
    pub copies: bool,
    /// A statement gives it another collection, which is new too.
    pub replaced: bool,
}

impl Grown {
    pub fn of(lir: &Lir) -> Grown {
        let mut found = Finder {
            lir,
            last: LastReads::of(lir),
            vars: HashMap::new(),
            #[cfg(test)]
            changes: Default::default(),
        };
        lir.tests.iter().for_each(|t| found.block(&t.body.stmts));
        walk::program_exprs(lir, &mut |e| match &e.kind {
            ExprKind::Block(b) => found.block(&b.stmts),
            ExprKind::Lambda(l) => {
                if let LambdaBody::Block(b) = &l.body {
                    found.block(&b.stmts);
                }
            }
            _ => {}
        });
        Grown {
            vars: found.vars,
            #[cfg(test)]
            changes: found.changes,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_own_change(&self, s: &Stmt) -> bool {
        self.changes.contains(&std::ptr::from_ref(s))
    }

    /// Of a `let` that stands in the program: whether nobody else has the collection that its local holds when a statement
    /// changes it.
    pub fn owner(&self, declared: &Stmt) -> Option<Owner> {
        self.vars.get(&std::ptr::from_ref(declared)).copied()
    }
}

struct Finder<'l> {
    lir: &'l Lir,
    last: LastReads<'l>,
    vars: HashMap<*const Stmt, Owner>,
    #[cfg(test)]
    changes: std::collections::HashSet<*const Stmt>,
}

impl<'l> Finder<'l> {
    /// The `let`s of these statements and of the blocks of the `if`s, the `match`es and the loops among them.
    fn block(&mut self, stmts: &'l [Stmt]) {
        for (i, s) in stmts.iter().enumerate() {
            if let StmtKind::Let { name, mutable: true, ty: LTy::List(_) | LTy::Set(_) | LTy::Map(..), value, .. } =
                &s.kind
                && !has_ways(value)
            {
                let mut var = Var {
                    lir: self.lir,
                    name,
                    last: &self.last,
                    loops: 0,
                    changed: false,
                    grows: false,
                    replaced: false,
                    shared: false,
                };
                var.stmts(&stmts[i + 1..]);
                let copies = !is_new(value);
                if (var.grows || var.changed && !copies) && !var.shared {
                    let owner = Owner { copies, replaced: var.replaced };
                    self.vars.insert(std::ptr::from_ref(s), owner);
                    #[cfg(test)]
                    walk::own_stmts(&stmts[i + 1..], &mut |s| {
                        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
                            && matches!(&place.root, PlaceRoot::Local(n) if n == name)
                            && !(matches!(s.kind, StmtKind::Assign { .. }) && place.path.is_empty())
                        {
                            self.changes.insert(std::ptr::from_ref(s));
                        }
                    });
                }
            }
            walk::nested(s).into_iter().for_each(|b| self.block(&b.stmts));
        }
    }
}

/// One `var`, followed through the statements behind it.
struct Var<'a, 'l> {
    lir: &'l Lir,
    name: &'a str,
    last: &'a LastReads<'l>,
    /// How many loops stand around a statement, up to the `var`.
    loops: u32,
    /// A statement changes the collection, and one in a loop, for which a copy at the beginning is a small price.
    changed: bool,
    grows: bool,
    replaced: bool,
    /// Somebody else may hold the collection when it is changed, or a change is one that has to be asked first.
    shared: bool,
}

impl<'l> Var<'_, 'l> {
    fn is(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Local(n) if n == self.name)
    }

    fn stmts(&mut self, all: &'l [Stmt]) {
        all.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &'l Stmt) {
        match &s.kind {
            StmtKind::Let { value, .. } => self.value(value),
            StmtKind::Assign { place, value } => {
                self.value(value);
                walk::keys(place).for_each(|k| self.value(k));
                if !self.is_root(place) {
                    return;
                }
                if place.path.is_empty() {
                    self.replaced = true;
                    self.shared |= !is_new(value);
                } else {
                    self.change(place);
                }
            }
            StmtKind::Mutate { place, op, args, was } => {
                args.iter().for_each(|a| self.value(a));
                walk::keys(place).for_each(|k| self.value(k));
                was.iter().for_each(|w| self.value(&w.read));
                if self.is_root(place) {
                    // Whether there is such a place is asked before the item is looked at.
                    self.shared |= place.path.is_empty() && *op == Prim::ListInsert;
                    self.change(place);
                }
            }
            StmtKind::Expr(e) => self.ends(e),
            StmtKind::Return(v) => v.iter().for_each(|e| self.ends(e)),
            StmtKind::Assert(e) => self.value(e),
            StmtKind::For { iter, body, .. } => {
                // Its items are read while the body runs.
                if !self.is(iter) || walk::locals(body).written.contains(self.name) {
                    self.value(iter);
                }
                self.turns(|v| v.stmts(&body.stmts));
            }
            StmtKind::While { cond, body } => {
                self.value(cond);
                self.turns(|v| v.stmts(&body.stmts));
            }
            StmtKind::If { cond, then, els } => {
                self.value(cond);
                self.stmts(&then.stmts);
                els.iter().for_each(|b| self.stmts(&b.stmts));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.value(scrutinee);
                for a in arms {
                    walk::pat_values(&a.pat).for_each(|x| self.value(x));
                    self.stmts(&a.body.stmts);
                }
            }
            StmtKind::Expect { subject, expect } => {
                self.value(subject);
                match expect {
                    Expected::Value(x) => self.value(x),
                    Expected::Fail { args, .. } => args.iter().for_each(|a| self.value(a)),
                }
            }
        }
    }

    fn turns(&mut self, body: impl FnOnce(&mut Self)) {
        self.loops += 1;
        body(self);
        self.loops -= 1;
    }

    fn is_root(&self, place: &Place) -> bool {
        matches!(&place.root, PlaceRoot::Local(n) if n == self.name)
    }

    /// A claim on the whole is asked of the new collection before it is there, so such a place keeps the old one.
    fn change(&mut self, place: &Place) {
        let whole = place.check.as_ref().filter(|_| place.path.is_empty());
        self.shared |= whole.is_some_and(|c| has_claims(self.lir, c)) || !place.around.is_empty();
        self.changed = true;
        self.grows |= self.loops > 0;
    }

    /// An expression whose statements run where it stands, for nothing beside it is evaluated.
    fn ends(&mut self, e: &'l Expr) {
        match &e.kind {
            ExprKind::Block(b) => self.stmts(&b.stmts),
            ExprKind::If { cond, then, els } => {
                self.value(cond);
                self.ends(then);
                self.ends(els);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.value(scrutinee);
                for a in arms {
                    walk::pat_values(&a.pat).for_each(|x| self.value(x));
                    self.ends(&a.value);
                }
            }
            _ => self.value(e),
        }
    }

    /// An expression whose value somebody may keep. Nothing in it may change the collection: what stands beside a change
    /// could have read it already.
    fn value(&mut self, e: &'l Expr) {
        if self.is(e) {
            self.shared |= !self.last.is_last(e);
            return;
        }
        match &e.kind {
            ExprKind::Block(b) => {
                self.shared |= walk::locals(b).written.contains(self.name);
                self.stmts(&b.stmts);
            }
            // It runs when somebody calls it.
            ExprKind::Lambda(_) => self.shared |= walk::mentions(e, self.name),
            _ => {
                let mut parts = Vec::new();
                walk::operands(e, &mut |x| parts.push(x));
                parts.into_iter().for_each(|x| self.operand(e, x));
            }
        }
    }

    /// `x`, which `of` is made of.
    fn operand(&mut self, of: &Expr, x: &'l Expr) {
        if self.is(x) && looks(of) {
            return;
        }
        match &x.kind {
            // It runs while `of` is evaluated, and nobody has it afterwards.
            ExprKind::Lambda(l) if runs_at_once(of) => {
                self.shared |= walk::locals(&l.body).written.contains(self.name);
                match &l.body {
                    LambdaBody::Expr(x) => self.value(x),
                    LambdaBody::Block(b) => self.stmts(&b.stmts),
                }
            }
            _ => self.value(x),
        }
    }
}

/// Whether nobody else can hold the collection that `e` makes.
fn is_new(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::List(_) | ExprKind::SetOf(_) | ExprKind::MapOf(_))
}

/// Whether the value comes from one of several places, each of which gives it by a statement of its own.
fn has_ways(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Block(_) | ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Hole(_))
}

/// Whether the type asks for more than its items and their types do.
fn has_claims(lir: &Lir, d: &DTy) -> bool {
    match d {
        DTy::Named(t) if let TypeDef::Alias { of } = &lir.ty(*t).def => has_claims(lir, of),
        DTy::List(_) | DTy::Set(_) | DTy::Map(..) => false,
        _ => true,
    }
}

/// Whether `e` only looks at the collections it is given: what it gives is none of them, nor has one of them in it.
fn looks(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Compare { .. } | ExprKind::Interp(_) => true,
        // An item, whatever it is.
        ExprKind::Prim { op: Prim::ListFirst | Prim::ListLast | Prim::ListGet | Prim::ListIndex, .. }
        | ExprKind::Prim { op: Prim::MapGet | Prim::MapIndex, .. } => true,
        ExprKind::Prim { .. } | ExprKind::Iter { .. } | ExprKind::CallFn { .. } => is_plain(&e.ty),
        _ => false,
    }
}

fn runs_at_once(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Prim { .. } | ExprKind::Iter { .. })
}

/// A value without parts, or one of a few of them.
fn is_plain(ty: &LTy) -> bool {
    match ty {
        LTy::Unit
        | LTy::Bool
        | LTy::Int
        | LTy::Text
        | LTy::Time
        | LTy::Decimal { .. }
        | LTy::Exact
        | LTy::Word(_)
        | LTy::Id(_)
        | LTy::Date
        | LTy::Url
        | LTy::Token
        | LTy::Regex
        | LTy::Float
        | LTy::Bytes
        | LTy::Qty(..) => true,
        LTy::Option(x) => is_plain(x),
        LTy::Tuple(parts) => parts.iter().all(is_plain),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::eval::value::Value;
    use crate::eval::{Halt, Machine, run_all, run_all_owning};
    use crate::facts::drawn::{corpus, ends, runs};
    use spec_lang_ir::FnId;
    use spec_lang_types::Checked;
    use spec_lang_world::Rng;
    use std::fmt::Write;
    use std::rc::Rc;

    /// Statements over the lists `xs` and `ys`, the list of lists `all`, the set `s` and the map `m`: they grow, are kept,
    /// handed on and given anew, in loops and out of them.
    struct Draw {
        rng: Rng,
        names: usize,
    }

    impl Draw {
        fn one<T: Copy>(&mut self, of: &[T]) -> T {
            of[self.rng.below(of.len() as u64) as usize]
        }

        fn number(&mut self) -> &'static str {
            self.one(&["1", "7", "n", "xs.size", "all.size", "sum(ys)", "(xs[0] else 2)", "(m[1] else xs.size)"])
        }

        fn stmts(&mut self, depth: usize, out: &mut String) {
            for _ in 0..=self.rng.below(3) {
                self.stmt(depth, out);
            }
        }

        fn stmt(&mut self, depth: usize, out: &mut String) {
            let list = self.one(&["xs", "ys"]);
            let of = self.number();
            let given = self.one(&[
                "xs",
                "ys",
                "[]",
                "[1, 2]",
                "same(xs)",
                "xs.take(2)",
                "(all[0] else [])",
                "given",
                "s.list",
            ]);
            let text = match self.rng.below(if depth == 0 { 13 } else { 18 }) {
                0..=4 => format!("{list}.push({of});"),
                5 => format!("{list} = {given};"),
                6 => format!("{list} = {list} + [{of}];"),
                7 => format!("all.push({list});"),
                8 => format!("{list}[{of}] = {of};"),
                9 => format!("if {list}.size > 1 {{ {list}.remove(0); }}"),
                10 => self
                    .one(&["s.insert(n);", "m[n] = xs.size;", "m.remove(1);", "kept = s; s.insert(xs.size);"])
                    .into(),
                11 => format!("n = n + {of};"),
                12 => self
                    .one(&["all = [xs];", "all[0] = ys;", "all[0].push(n);", "xs = []; all.push(ys); ys = [];"])
                    .into(),
                more => {
                    self.names += 1;
                    let i = format!("i{}", self.names);
                    let mut body = String::new();
                    self.stmts(depth - 1, &mut body);
                    match more {
                        13 | 14 => format!("for {i} in 0..<3 {{ {body} }}"),
                        15 => format!("for {i} in {list}.take(3) {{ {list}.push({i}); {body} }}"),
                        16 => format!("for {i} in {list} {{ if n > 40 {{ return all; }} n = n + 1; {body} }}"),
                        _ => format!("if {of} > 2 {{ {body} }} else {{ {list}.push(0); }}"),
                    }
                }
            };
            write!(out, "{text} ").unwrap();
        }

        fn program(seed: u64) -> Lir {
            let mut draw = Draw { rng: Rng::new(seed), names: 0 };
            let mut body = String::new();
            (0..4).for_each(|_| draw.stmts(2, &mut body));
            let text = format!(
                "fn f(given: List[Int]) -> List[List[Int]] = {{ var xs: List[Int] = []; var ys = given; \
                 var all: List[List[Int]] = []; var s: Set[Int] = Set(); var kept: Set[Int] = Set(); \
                 var m: Map[Int, Int] = Map(); var n = 0; {body} \
                 return all + [xs, ys, s.list, kept.list, m.values, [n]]; }}
                 fn sum(xs: List[Int]) -> Int = xs.sum(); fn same(xs: List[Int]) -> List[Int] = xs;"
            );
            let p = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text)]);
            crate::lower(&Checked::typed(p.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()).unwrap()
        }
    }

    /// What `f` gives of a few lists, or how it stops.
    fn ran(lir: &Lir, grown: Option<Rc<Grown>>) -> Vec<String> {
        let mut m = Machine::new(lir).unwrap_or_else(|_| panic!("no machine"));
        m.grown = grown;
        let lists = [vec![], vec![4], vec![3, 1, 2]].map(|xs| Value::list(xs.into_iter().map(Value::Int).collect()));
        let f = FnId(lir.fns.iter().position(|f| f.info.name == "f").unwrap() as u32);
        let said = lists.map(|xs| match m.call_fn(f, vec![Some(xs)]) {
            Ok(v) => format!("{v:?}"),
            Err(Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d)) => format!("{}: {}", d.code, d.message),
            Err(_) => "a failure".into(),
        });
        said.to_vec()
    }

    #[test]
    fn nobody_shares_what_a_local_is_said_to_own() {
        let mut found = 0;
        for (name, lir) in corpus() {
            found += Grown::of(&lir).vars.len();
            assert_eq!(ends(run_all_owning(&lir, runs())), ends(run_all(&lir, runs())), "{name}");
        }
        assert!(found > 40, "{found} in the corpus");
        let (mut own, mut changes) = (0, 0);
        for seed in 0..2_000 {
            let lir = Draw::program(seed);
            let grown = Rc::new(Grown::of(&lir));
            own += grown.vars.len();
            changes += grown.changes.len();
            assert_eq!(ran(&lir, Some(grown)), ran(&lir, None), "{seed}");
        }
        println!("{found} in the corpus, {own} with {changes} changes in drawn programs");
        assert!(own > 2_000, "{own} in drawn programs");
    }
}
