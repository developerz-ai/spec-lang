//! Which reads of a local are its last: a printer whose language moves values gives such a read the value itself, and a
//! copy to every other.

use crate::node::*;
use crate::program::*;
use crate::walk;
use spec_lang_ir::RuleKind;
use std::collections::{BTreeSet, HashSet};

/// The last reads of the parameters and locals of every `fn` and rule, and of the lambdas in them. No other read is one,
/// that of a test, a law or a pretend neither.
#[derive(Debug, Default)]
pub struct LastReads<'l> {
    /// By address: the program is borrowed, so nothing in it can move or go.
    reads: HashSet<*const Expr>,
    program: std::marker::PhantomData<&'l Lir>,
}

impl<'l> LastReads<'l> {
    pub fn of(lir: &'l Lir) -> LastReads<'l> {
        let mut b = Backwards { last: LastReads::default(), live: Names::new(), held: Names::new(), leave: Vec::new() };
        for f in &lir.fns {
            b.declaration(&f.guards, &f.pre, &f.olds, &f.body, &f.post);
        }
        for r in &lir.rules {
            // The arguments of these are kept: beside the reply, or in the run, whose passes begin with them again.
            if r.replay.is_none() && r.kind == RuleKind::Rule {
                b.declaration(&r.guards, &r.pre, &r.olds, &r.body, &r.post);
            }
        }
        b.last
    }

    /// Whether nothing that runs after `read`, an [`ExprKind::Local`] of the program, can read the same value of the local:
    /// not in this call, on no way out of it, and in no later turn of a loop around it.
    pub fn is_last(&self, read: &'l Expr) -> bool {
        self.reads.contains(&std::ptr::from_ref(read))
    }
}

type Names = BTreeSet<String>;

/// Goes through a body from its end to its beginning.
struct Backwards<'l> {
    last: LastReads<'l>,
    /// The locals whose value here something later may read.
    live: Names,
    /// Those whose value here is read when what follows fails, by a fallback around it: a write that comes first is no
    /// reason to let go of them.
    held: Names,
    /// What is read where a `return` goes, of the innermost block last.
    leave: Vec<Names>,
}

impl<'l> Backwards<'l> {
    fn declaration(
        &mut self,
        guards: &'l [Guard],
        pre: &'l [Contract],
        olds: &'l [(String, Expr)],
        body: &'l Body,
        post: &'l [Contract],
    ) {
        self.live.clear();
        post.iter().rev().for_each(|c| self.expr(&c.cond));
        self.leave.push(self.live.clone());
        if let Some(e) = body.expr() {
            self.expr(e);
        }
        self.leave.pop();
        for (name, value) in olds.iter().rev() {
            self.live.remove(name);
            self.expr(value);
        }
        // In the order they run: access, the edges, `pre`, the other guards (`program::Rule`).
        let mut late = guards.iter().rev().peekable();
        while let Some(g) = late.next_if(|g| g.kind == GuardKind::Guard) {
            self.guard(g);
        }
        pre.iter().rev().for_each(|c| self.expr(&c.cond));
        late.for_each(|g| self.guard(g));
    }

    /// The arguments of its failure are read when it does not hold, and when it could not be evaluated to its end.
    fn guard(&mut self, g: &'l Guard) {
        g.error.args.iter().rev().for_each(|a| self.expr(a));
        self.expr(&g.cond);
    }

    fn read(&mut self, n: &str) {
        self.live.insert(n.to_string());
    }

    /// A new value takes the place of the one before.
    fn written(&mut self, n: &str) {
        if !self.held.contains(n) {
            self.live.remove(n);
        }
    }

    // ---- expressions ----

    /// Everything it reads is live before it, and all that was live after it still is: a write inside it may not run.
    fn expr(&mut self, e: &'l Expr) {
        match &e.kind {
            ExprKind::Local(n) => {
                if !self.live.contains(n) {
                    self.last.reads.insert(std::ptr::from_ref(e));
                }
                self.read(n);
            }
            ExprKind::Block(b) => {
                let after = self.live.clone();
                self.leave.push(after.clone());
                self.stmts(&b.stmts);
                self.leave.pop();
                self.live.extend(after);
            }
            ExprKind::Lambda(l) => self.lambda(e, l),
            ExprKind::If { cond, then, els } => {
                let after = self.live.clone();
                self.expr(els);
                let of_else = std::mem::replace(&mut self.live, after);
                self.expr(then);
                self.live.extend(of_else);
                self.expr(cond);
            }
            ExprKind::Else { value, fallback, .. } => {
                self.expr(fallback);
                // The value may fail anywhere, and then the fallback and all after it see what it left.
                self.holding(|b| b.expr(value));
            }
            ExprKind::TryCall(x) => self.holding(|b| b.expr(x)),
            ExprKind::Match { scrutinee, arms } => {
                let after = std::mem::take(&mut self.live);
                for a in arms.iter().rev() {
                    let next = std::mem::replace(&mut self.live, after.clone());
                    self.expr(&a.value);
                    self.live.extend(next);
                    self.pattern(&a.pat);
                }
                self.live.extend(after);
                self.expr(scrutinee);
            }
            _ => {
                let mut parts = Vec::new();
                walk::operands(e, &mut |x| parts.push(x));
                parts.into_iter().rev().for_each(|x| self.expr(x));
            }
        }
    }

    /// `part` can end at any point, and what is live after it is read then as well.
    fn holding(&mut self, part: impl FnOnce(&mut Self)) {
        let more: Vec<String> = self.live.difference(&self.held).cloned().collect();
        self.held.extend(more.iter().cloned());
        part(self);
        more.iter().for_each(|n| {
            self.held.remove(n);
        });
    }

    /// Making it copies what it captures. Its body may run any number of times, each time from those copies.
    fn lambda(&mut self, e: &'l Expr, l: &'l Lambda) {
        let captured = walk::locals(e).read;
        let live = std::mem::replace(&mut self.live, captured.clone());
        let held = std::mem::replace(&mut self.held, captured.clone());
        match &l.body {
            LambdaBody::Expr(x) => self.expr(x),
            LambdaBody::Block(b) => {
                self.leave.push(captured.clone());
                self.stmts(&b.stmts);
                self.leave.pop();
            }
        }
        (self.live, self.held) = (live, held);
        self.live.extend(captured);
    }

    fn pattern(&mut self, p: &'l Pat) {
        for s in p.steps.iter().rev() {
            match s {
                PatStep::Bind { name, .. } => self.written(name),
                PatStep::Equals { value, .. } => self.expr(value),
                PatStep::Within { lo, hi, .. } => {
                    self.expr(hi);
                    self.expr(lo);
                }
                PatStep::Tag { .. } | PatStep::Event { .. } | PatStep::Error { .. } | PatStep::Never => {}
            }
        }
    }

    // ---- statements ----

    fn stmts(&mut self, all: &'l [Stmt]) {
        all.iter().rev().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &'l Stmt) {
        match &s.kind {
            StmtKind::Let { name, value, .. } => {
                self.written(name);
                self.expr(value);
            }
            StmtKind::Assign { place, value } => {
                match &place.root {
                    PlaceRoot::Local(n) if place.path.is_empty() => self.written(n),
                    PlaceRoot::Local(n) => self.read(n),
                    PlaceRoot::State(_) => {}
                }
                self.keys(place);
                self.expr(value);
            }
            StmtKind::Mutate { place, args, was, .. } => {
                if let Some(was) = was {
                    self.written(&was.name);
                }
                if let PlaceRoot::Local(n) = &place.root {
                    self.read(n);
                }
                self.keys(place);
                args.iter().rev().for_each(|a| self.expr(a));
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e),
            StmtKind::Return(v) => {
                self.live = self.leave.last().cloned().unwrap_or_default();
                self.live.extend(self.held.iter().cloned());
                v.iter().for_each(|e| self.expr(e));
            }
            StmtKind::For { var, iter, body, .. } => {
                let mut again = walk::locals(body).read;
                again.remove(var);
                self.turns(again, body);
                self.expr(iter);
            }
            StmtKind::While { cond, body } => {
                let mut again = walk::locals(body).read;
                again.extend(walk::locals(cond).read);
                self.turns(again, body);
                self.expr(cond);
            }
            StmtKind::If { cond, then, els } => {
                let after = self.live.clone();
                els.iter().for_each(|b| self.stmts(&b.stmts));
                let of_else = std::mem::replace(&mut self.live, after);
                self.stmts(&then.stmts);
                self.live.extend(of_else);
                self.expr(cond);
            }
            StmtKind::Match { scrutinee, arms } => {
                let after = std::mem::take(&mut self.live);
                for a in arms.iter().rev() {
                    let next = std::mem::replace(&mut self.live, after.clone());
                    self.stmts(&a.body.stmts);
                    self.live.extend(next);
                    self.pattern(&a.pat);
                }
                self.live.extend(after);
                self.expr(scrutinee);
            }
            StmtKind::Expect { subject, expect } => {
                match expect {
                    Expected::Value(x) => self.expr(x),
                    Expected::Fail { args, .. } => args.iter().rev().for_each(|a| self.expr(a)),
                }
                self.expr(subject);
            }
        }
    }

    /// The body of a loop, whose next turn reads `again`.
    fn turns(&mut self, again: Names, body: &'l Block) {
        self.live.extend(again);
        let outside = self.live.clone();
        self.stmts(&body.stmts);
        self.live.extend(outside);
    }

    fn keys(&mut self, p: &'l Place) {
        let keys: Vec<&Expr> = walk::keys(p).collect();
        keys.into_iter().rev().for_each(|k| self.expr(k));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::eval::run_all_taking;
    use crate::eval::{Machine, run_all};
    use crate::facts::drawn::{Draw, corpus, ends, runs};
    use spec_lang_types::Checked;
    use std::rc::Rc;

    fn lowered(src: &str) -> Lir {
        let p = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), src.to_string())]);
        crate::lower(&Checked::typed(p.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()).unwrap()
    }

    /// The locals read in `f`, in the order of the source; one with a star at its last read.
    fn reads(lir: &Lir) -> String {
        let last = LastReads::of(lir);
        let f = lir.fns.iter().find(|f| f.info.name == "f").unwrap();
        let mut found = Vec::new();
        walk::exprs(f.body.expr().unwrap(), &mut |e| {
            if let ExprKind::Local(n) = &e.kind {
                found.push((e.span.lo, format!("{n}{}", if last.is_last(e) { "*" } else { "" })));
            }
        });
        found.sort();
        found.into_iter().map(|(_, n)| n).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_read_is_the_last_when_nothing_after_it_reads_the_value() {
        let cases = [
            ("fn f(x: Int) -> Int = x + x;", "x x*"),
            ("fn f(x: Int, y: Int) -> Int = if x > 0 then x + y else y;", "x x* y* y*"),
            ("fn f(x: Int) -> Int = { var y = x; y = y + 1; return y; }", "x* y* y*"),
            ("fn f(x: Int) -> Int = { var s = 0; for i in 0..<3 { s = s + x + i; } return s; }", "s* x i* s*"),
            ("fn f(xs: List[Int], k: Int) -> List[Int] = xs.map(it + k);", "xs* it* k"),
            ("fn f(xs: List[Int]) -> Int = xs[3] else xs.size;", "xs xs*"),
            ("fn f(xs: List[Int]) -> Int = { if xs.size > 3 { return xs.size; } return xs.size + 1; }", "xs xs* xs*"),
        ];
        for (src, want) in cases {
            assert_eq!(reads(&lowered(src)), want, "{src}");
        }
    }

    #[test]
    fn a_contract_reads_after_the_body() {
        let mut lir = lowered("fn f(x: Int) -> Int = x;");
        assert_eq!(reads(&lir), "x*");
        let f = lir.fns.iter_mut().find(|f| f.info.name == "f").unwrap();
        let cond = f.body.expr().unwrap().clone();
        f.post.push(Contract { span: cond.span, cond, text: String::new() });
        assert_eq!(reads(&lir), "x");
    }

    /// The evaluator takes the value out of the local at each last read, so one that is not the last leaves a later read
    /// with nothing.
    #[test]
    fn no_run_reads_a_local_after_its_last_read() {
        let mut found = 0;
        for (name, lir) in corpus() {
            found += LastReads::of(&lir).reads.len();
            assert_eq!(ends(run_all_taking(&lir, runs())), ends(run_all(&lir, runs())), "{name}");
        }
        assert!(found > 500, "{found} last reads");
        let mut taken = 0;
        for seed in 0..1_000 {
            let lir = Draw::program(seed);
            let machine = || Machine::new(&lir).unwrap_or_else(|_| panic!("{seed}: no machine"));
            let (mut plain, mut taking) = (machine(), machine());
            let last = Rc::new(LastReads::of(&lir));
            taken += last.reads.len();
            taking.last = Some(last);
            assert_eq!(Draw::run(&mut taking, seed), Draw::run(&mut plain, seed), "{seed}");
        }
        println!("{found} last reads in the corpus, {taken} in drawn programs");
        assert!(taken > 5_000, "{taken} last reads");
    }
}
