//! Programs to try a fact on by running them: those of the corpus, and drawn ones that are made to break it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use crate::build::*;
use crate::eval::value::Value;
use crate::eval::{CheckOutcome, Config, Halt, Machine, TRUSTED};
use crate::node::*;
use crate::program::*;
use crate::{DTy, LTy, Lir, Prim, lower, walk};
use spec_lang_ir::{FnId, RuleId, StateId};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use std::path::Path;

/// Every program of `src/corpus` that lowers, and those of two POCs, with its name.
pub(crate) fn corpus() -> impl Iterator<Item = (String, Lir)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut dirs: Vec<_> = std::fs::read_dir(src.join("corpus")).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.retain(|d| d.is_dir());
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    dirs.extend(["todo-app", "platformer"].map(|poc| src.join("../pocs").join(poc).join("src")));
    dirs.into_iter().filter_map(|dir| {
        let p = Checked::typed(spec_lang_ir::load_project(&dir).ok()?).ok()?;
        Some((dir.display().to_string(), lower(&p).ok()?))
    })
}

/// Fewer runs than a judge makes: what is compared is one program with itself.
pub(crate) fn runs() -> Config {
    Config { runs: 5, traces: 5, ..Config::default() }
}

/// How each check ended.
pub(crate) fn ends(all: Vec<CheckOutcome>) -> Vec<String> {
    let why = |c: &CheckOutcome| c.diag.as_ref().map_or(String::new(), |d| format!("{}: {}", d.code, d.message));
    all.iter().map(|c| format!("{} {:?} {}", c.name, c.status, why(c))).collect()
}

/// `state small: 0..=100`, `state wide: Int`, `rule bump(k: Int)`, `fn near(k: Int) -> 0..=7`, and a function `f` of
/// drawn statements.
pub(crate) struct Draw {
    rng: Rng,
    /// The locals in scope; of a `var`, the declared type that every write checks.
    scope: Vec<(String, Option<Option<DTy>>)>,
    names: usize,
    /// Whether it writes numbers near the ends of 128 bits. Most such programs stop early, so every second one has none.
    wide: bool,
}

const SMALL: StateId = StateId(0);
const WIDE: StateId = StateId(1);

fn range(lo: i128, hi: i128) -> DTy {
    DTy::Range { lo, hi, inclusive: true }
}

fn assign(root: PlaceRoot, check: Option<DTy>, value: Expr) -> Stmt {
    let place = Place { root, path: Vec::new(), ty: LTy::Int, check, trusted: false, key: None, around: Vec::new() };
    stmt(StmtKind::Assign { place, value })
}

fn binary(op: Prim, a: Expr, b: Expr) -> Expr {
    prim(op, vec![a, b], LTy::Int)
}

impl Draw {
    fn of(&mut self, n: u64) -> u64 {
        self.rng.below(n)
    }

    fn name(&mut self) -> String {
        self.names += 1;
        format!("x{}", self.names)
    }

    fn literal(&mut self) -> Expr {
        let n = match self.of(30) {
            0..=2 if !self.wide => 100,
            0 => i128::MAX - i128::from(self.of(3)),
            1 => i128::MIN + i128::from(self.of(3)),
            2 => 1 << self.of(126),
            _ => i128::from(self.of(24)) - 8,
        };
        int(n, LTy::Int)
    }

    fn leaf(&mut self) -> Expr {
        match self.of(6) {
            0 => self.literal(),
            1 => node(ExprKind::State(if self.of(2) == 0 { SMALL } else { WIDE }), LTy::Int),
            _ => {
                let n = self.of(self.scope.len() as u64);
                local(&self.scope[usize::try_from(n).unwrap()].0, LTy::Int)
            }
        }
    }

    fn list(&mut self) -> Expr {
        let ints = LTy::list(LTy::Int);
        match self.of(4) {
            0 => node(ExprKind::List((0..=self.of(3)).map(|_| self.expr(1)).collect()), ints),
            1 => {
                let (lo, hi) = (self.of(9), self.of(9));
                let [lo, hi] = [lo, hi].map(|n| Box::new(int(i128::from(n) - 4, LTy::Int)));
                let range = node(ExprKind::Range { lo, hi, inclusive: self.of(2) == 0 }, LTy::range(LTy::Int));
                prim(Prim::RangeList, vec![range], ints)
            }
            _ => local("bytes", ints),
        }
    }

    /// `x => e`, or for a fold `(a, x) => e`.
    fn lambda(&mut self, params: usize) -> Expr {
        let names: Vec<String> = (0..params).map(|_| self.name()).collect();
        let before = self.scope.len();
        self.scope.extend(names.iter().map(|n| (n.clone(), None)));
        let body = self.expr(1);
        self.scope.truncate(before);
        let outside = walk::locals(&body).read.into_iter().filter(|n| !names.contains(n));
        let ty = |n: &str| if n == "bytes" { LTy::list(LTy::Int) } else { LTy::Int };
        let captures = outside.map(|n| (n.clone(), ty(&n))).collect();
        let body = LambdaBody::Expr(body);
        let params = names.into_iter().map(|n| (n, LTy::Int)).collect::<Vec<_>>();
        let ty = LTy::func(vec![LTy::Int; params.len()], LTy::Int);
        node(ExprKind::Lambda(Box::new(Lambda { params, captures, result: LTy::Int, body })), ty)
    }

    fn expr(&mut self, depth: u32) -> Expr {
        if depth == 0 || self.of(5) == 0 {
            return self.leaf();
        }
        let d = depth - 1;
        let ints = LTy::list(LTy::Int);
        match self.of(20) {
            0..=4 => binary(Prim::IntAdd, self.expr(d), self.expr(d)),
            5..=7 => binary(Prim::IntSub, self.expr(d), self.expr(d)),
            8 | 9 => binary(Prim::IntMul, self.expr(d), self.expr(d)),
            10 => {
                let (a, b) = (self.expr(d), self.expr(d));
                let natural = |x| binary(Prim::IntMax, x, int(0, LTy::Int));
                match self.of(6) {
                    0 => binary(Prim::IntMin, a, b),
                    1 => binary(Prim::IntMax, a, b),
                    2 => binary(Prim::IntMod, a, b),
                    3 => binary(Prim::IntBand, natural(a), natural(b)),
                    4 => binary(Prim::IntBxor, natural(a), natural(b)),
                    _ => binary(Prim::IntPow, a, binary(Prim::IntMod, b, int(4, LTy::Int))),
                }
            }
            11 => prim(if self.of(2) == 0 { Prim::IntNeg } else { Prim::IntAbs }, vec![self.expr(d)], LTy::Int),
            12 => {
                let [cond, then, els] = [self.cond(d), self.expr(d), self.expr(d)].map(Box::new);
                node(ExprKind::If { cond, then, els }, LTy::Int)
            }
            13 => {
                let (list, by) = (self.list(), self.lambda(1));
                let mapped = prim(Prim::ListMap, vec![list, by], ints);
                prim(if self.of(2) == 0 { Prim::ListMax } else { Prim::ListSize }, vec![mapped], LTy::Int)
            }
            14 => prim(Prim::ListFold, vec![self.list(), self.expr(d), self.lambda(2)], LTy::Int),
            15 if self.of(2) == 0 => self.fails_before_a_write(),
            15 | 16 => {
                let at = |d: &mut Draw| prim(Prim::ListIndex, vec![d.list(), d.leaf()], LTy::Int);
                let value = if self.of(2) == 0 { at(self) } else { self.expr(d) };
                let [value, fallback] = [value, self.leaf()].map(Box::new);
                node(ExprKind::Else { value, fallback, unwrap: false }, LTy::Int)
            }
            17 => node(ExprKind::CallFn { func: FnId(0), args: vec![Some(self.expr(d))] }, LTy::Int),
            18 => node(ExprKind::CallRule { rule: RuleId(0), args: vec![Some(self.expr(d))] }, LTy::Int),
            _ => {
                let mut stmts = self.stmts(d);
                stmts.push(stmt(StmtKind::Return(Some(self.expr(d)))));
                block(stmts, LTy::Int)
            }
        }
    }

    fn compares(&mut self) -> Prim {
        let ops = [Prim::IntLt, Prim::IntLe, Prim::IntGt, Prim::IntGe, Prim::Eq, Prim::Ne];
        ops[usize::try_from(self.of(6)).unwrap()]
    }

    fn cond(&mut self, depth: u32) -> Expr {
        match self.of(9) {
            0 => prim(Prim::Not, vec![self.cond(depth)], LTy::Bool),
            4 => match self.var() {
                Some(x) => self.written_after(x),
                None => self.cond(0),
            },
            1 | 2 => {
                let op = [Logic::And, Logic::Or, Logic::Implies][usize::try_from(self.of(3)).unwrap()];
                let [left, right] = [self.cond(depth), self.cond(depth)].map(Box::new);
                node(ExprKind::Logic { op, left, right }, LTy::Bool)
            }
            3 => {
                let links = vec![(Prim::ListContains, self.list())];
                node(ExprKind::Compare { first: Box::new(self.leaf()), links }, LTy::Bool)
            }
            _ => {
                let first = Box::new(self.expr(depth.min(1)));
                let links = (0..=self.of(2)).map(|_| (self.compares(), self.leaf())).collect();
                node(ExprKind::Compare { first, links }, LTy::Bool)
            }
        }
    }

    /// `x < 5 and { x = y; return x; } > z`: what the left side says of `x` holds no more when all of it does.
    fn written_after(&mut self, (name, check): (String, Option<DTy>)) -> Expr {
        let compare = |x, op, y| node(ExprKind::Compare { first: Box::new(x), links: vec![(op, y)] }, LTy::Bool);
        let [first, then] = [self.compares(), self.compares()];
        let x = || local(&name, LTy::Int);
        let left = Box::new(compare(x(), first, self.leaf()));
        let write = assign(PlaceRoot::Local(name.clone()), check, self.expr(1));
        let written = block(vec![write, stmt(StmtKind::Return(Some(x())))], LTy::Int);
        let right = Box::new(compare(written, then, self.leaf()));
        node(ExprKind::Logic { op: Logic::And, left, right }, LTy::Bool)
    }

    /// `{ let y = x; let z = list[n]; x = e; return y; } else x`: the write that would make the first read of `x` its
    /// last may never come.
    fn fails_before_a_write(&mut self) -> Expr {
        let Some((x, check)) = self.var() else { return self.leaf() };
        let (y, z) = (self.name(), self.name());
        let get = |n: &str| local(n, LTy::Int);
        let keep = |name, value| stmt(StmtKind::Let { name, mutable: false, ty: LTy::Int, check: None, value });
        let item = prim(Prim::ListIndex, vec![self.list(), self.leaf()], LTy::Int);
        let write = assign(PlaceRoot::Local(x.clone()), check, self.expr(1));
        let stmts = vec![keep(y.clone(), get(&x)), keep(z, item), write, stmt(StmtKind::Return(Some(get(&y))))];
        let [value, fallback] = [block(stmts, LTy::Int), get(&x)].map(Box::new);
        node(ExprKind::Else { value, fallback, unwrap: false }, LTy::Int)
    }

    /// One of the `var`s in scope, and the declared type that a write to it checks.
    fn var(&mut self) -> Option<(String, Option<DTy>)> {
        let vars: Vec<(String, Option<DTy>)> =
            self.scope.iter().filter_map(|(n, var)| Some((n.clone(), var.clone()?))).collect();
        self.rng.pick(&vars).cloned()
    }

    fn block(&mut self, depth: u32, last: Vec<Stmt>) -> Block {
        let before = self.scope.len();
        let mut stmts = self.stmts(depth);
        self.scope.truncate(before);
        stmts.extend(last);
        Block { stmts, ty: LTy::Int, span: int(0, LTy::Int).span }
    }

    fn stmts(&mut self, depth: u32) -> Vec<Stmt> {
        let before = self.scope.len();
        let mut out = Vec::new();
        for _ in 0..=self.of(4) {
            self.stmt(depth, &mut out);
        }
        self.scope.truncate(before);
        // What a later statement of the caller names must be there.
        out
    }

    fn stmt(&mut self, depth: u32, out: &mut Vec<Stmt>) {
        let d = depth.saturating_sub(1);
        match self.of(14) {
            0..=2 => {
                let (value, mutable) = (self.expr(2), self.of(2) == 0);
                let check = (self.of(6) == 0).then(|| range(-1000, 1000));
                let name = self.name();
                self.scope.push((name.clone(), mutable.then(|| check.clone())));
                out.push(stmt(StmtKind::Let { name, mutable, ty: LTy::Int, check, value }));
            }
            3..=5 => {
                if let Some((name, check)) = self.var() {
                    out.push(assign(PlaceRoot::Local(name), check, self.expr(2)));
                }
            }
            6 => out.push(assign(PlaceRoot::State(WIDE), Some(DTy::Int), self.expr(2))),
            7 => {
                let small = binary(Prim::IntMod, self.expr(1), int(101, LTy::Int));
                out.push(assign(PlaceRoot::State(SMALL), Some(range(0, 100)), small));
            }
            8 | 9 if depth > 0 => {
                let leaves =
                    if self.of(3) == 0 { vec![stmt(StmtKind::Return(Some(self.expr(1))))] } else { Vec::new() };
                let (cond, then) = (self.cond(1), self.block(d, leaves));
                let els = (self.of(2) == 0).then(|| self.block(d, Vec::new()));
                out.push(stmt(StmtKind::If { cond, then, els }));
            }
            10 if depth > 0 => {
                // `var i = 0; while i < n and cond { ..; i = i + 1; }`: it ends, whatever the body does.
                let (i, cond, n) = (self.name(), self.cond(1), i128::from(self.of(5)));
                let turn = || local(&i, LTy::Int);
                let next = assign(PlaceRoot::Local(i.clone()), None, binary(Prim::IntAdd, turn(), int(1, LTy::Int)));
                let begin = StmtKind::Let {
                    name: i.clone(),
                    mutable: true,
                    ty: LTy::Int,
                    check: None,
                    value: int(0, LTy::Int),
                };
                self.scope.push((i.clone(), None));
                let body = self.block(d, vec![next]);
                self.scope.pop();
                let left = Box::new(prim(Prim::IntLt, vec![turn(), int(n, LTy::Int)], LTy::Bool));
                let cond = node(ExprKind::Logic { op: Logic::And, left, right: Box::new(cond) }, LTy::Bool);
                out.extend([stmt(begin), stmt(StmtKind::While { cond, body })]);
            }
            11 if depth > 0 => {
                let (var, iter) = (self.name(), self.list());
                self.scope.push((var.clone(), None));
                let body = self.block(d, Vec::new());
                self.scope.pop();
                out.push(stmt(StmtKind::For { var, ty: LTy::Int, iter, body }));
            }
            12 => self.called_later(out),
            13 => {
                if let Some(x) = self.var() {
                    let read = StmtKind::Let {
                        name: self.name(),
                        mutable: false,
                        ty: LTy::Int,
                        check: None,
                        value: local(&x.0, LTy::Int),
                    };
                    let (cond, then) = (self.written_after(x), block(vec![stmt(read)], LTy::Unit));
                    let ExprKind::Block(then) = then.kind else { return };
                    out.push(stmt(StmtKind::If { cond, then, els: None }));
                }
            }
            _ => out.push(stmt(StmtKind::Expr(self.expr(2)))),
        }
    }

    /// `let f = x => e; small = 7; let y = f(z);`: what `e` reads of a state is of the call, not of the `let`.
    fn called_later(&mut self, out: &mut Vec<Stmt>) {
        let (f, y, value) = (self.name(), self.name(), self.lambda(1));
        let ty = value.ty.clone();
        out.push(stmt(StmtKind::Let { name: f.clone(), mutable: false, ty: ty.clone(), check: None, value }));
        let small = int(i128::from(self.of(101)), LTy::Int);
        out.push(assign(PlaceRoot::State(SMALL), Some(range(0, 100)), small));
        let call = ExprKind::CallLambda { callee: Box::new(local(&f, ty)), args: vec![self.leaf()] };
        let value = node(call, LTy::Int);
        out.push(stmt(StmtKind::Let { name: y.clone(), mutable: false, ty: LTy::Int, check: None, value }));
        self.scope.push((y, None));
    }

    pub(crate) fn program(seed: u64) -> Lir {
        let scope = ["a", "b", "c"].map(|n| (n.to_string(), None)).to_vec();
        Draw { rng: Rng::new(seed), scope, names: 0, wide: seed.is_multiple_of(2) }.lir()
    }

    /// What `f` gives and how it stops, four times in one world.
    pub(crate) fn run(m: &mut Machine<'_>, seed: u64) -> [Result<String, &'static str>; 4] {
        let mut rng = Rng::new(seed);
        [0; 4].map(|_| {
            let bytes = (0..rng.below(4)).map(|_| Value::Int(rng.between(0, 255))).collect();
            let b = if seed.is_multiple_of(2) && rng.chance(1, 8) {
                rng.between(i128::MIN, i128::MAX)
            } else {
                rng.between(-20, 20)
            };
            let [a, c] = [(-5, 5), (0, 1000)].map(|(lo, hi)| Value::Int(rng.between(lo, hi)));
            match m.call_fn(FnId(1), [a, Value::Int(b), c, Value::list(bytes)].map(Some).to_vec()) {
                Ok(v) => Ok(format!("{v:?}")),
                Err(Halt::Fatal(d)) if d.message.contains(TRUSTED) => Err(TRUSTED),
                Err(Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d)) => Err(d.code),
                Err(_) => Err("a failure"),
            }
        })
    }

    fn lir(mut self) -> Lir {
        let k = || local("k", LTy::Int);
        let mut near = func("near", vec![param("k", LTy::Int, DTy::Int)], binary(Prim::IntMod, k(), int(8, LTy::Int)));
        near.result_check = Some(range(0, 7));
        let params = vec![
            param("a", LTy::Int, range(-5, 5)),
            param("b", LTy::Int, DTy::Int),
            param("c", LTy::Int, range(0, 1000)),
            param("bytes", LTy::list(LTy::Int), DTy::List(Box::new(range(0, 255)))),
        ];
        let mut stmts = Vec::new();
        for _ in 0..6 {
            self.stmt(2, &mut stmts);
        }
        stmts.push(stmt(StmtKind::Return(Some(self.expr(2)))));
        let f = func("f", params, block(stmts, LTy::Int));
        let wide = || node(ExprKind::State(WIDE), LTy::Int);
        let more = assign(PlaceRoot::State(WIDE), Some(DTy::Int), binary(Prim::IntAdd, wide(), k()));
        let back = stmt(StmtKind::Return(Some(wide())));
        let bump = rule("bump", vec![param("k", LTy::Int, DTy::Int)], block(vec![more, back], LTy::Int));
        let mut lir = crate::build::lir(vec![near, f], vec![bump]);
        let state = |name: &str, check, init| State {
            info: info(name),
            ty: LTy::Int,
            check,
            init: Some(int(init, LTy::Int)),
            role: StateRole::Program,
            level: None,
        };
        lir.states = vec![state("small", range(0, 100), 7), state("wide", DTy::Int, -3)];
        lir
    }
}
