//! Programs whose cases are worked out by hand, for what no line of `values.tsv` says: numbers that keep a name, declared
//! types, arrays.

use super::{End, Gives, Made, ROUNDING, boolean};
use crate::build::{block, func, info, int, local, node, param, prim, stmt, text};
use crate::node::{Block, Expr, ExprKind, Lambda, LambdaBody, Part, Place, PlaceRoot, PlaceStep, StmtKind};
use crate::program::Func;
use crate::{DTy, LTy, Lir, Prim};
use spec_lang_ir::num::{Currency, Dim, DimAtom, F64, Word};

/// What a call must give: a value, or the code it stops with.
type Case = (Vec<Expr>, Result<Expr, &'static str>);

/// These functions, each with its cases.
fn program(fns: Vec<(Func, Vec<Case>)>) -> (Lir, Vec<End<'static>>) {
    let mut made = Made::default();
    for (at, (f, cases)) in fns.into_iter().enumerate() {
        made.fns.push(f);
        made.cases.extend(
            cases.into_iter().map(|(args, gives)| (at, args, gives.map_or_else(Gives::Stop, Gives::Value), "")),
        );
    }
    made.finish()
}

/// The cases of a function of numbers of these types: its arguments, and what it gives of type `ty`.
fn numbers(args: &[LTy], ty: &LTy, cases: &[(&[i128], Result<i128, &'static str>)]) -> Vec<Case> {
    let case = |(given, gives): &(&[i128], Result<i128, &'static str>)| {
        let given = args.iter().zip(*given).map(|(t, n)| int(*n, t.clone())).collect();
        (given, gives.map(|n| int(n, ty.clone())))
    };
    cases.iter().map(case).collect()
}

/// Numbers under a name, in the operations of the language: what they give is under one again.
pub fn named() -> (Lir, Vec<End<'static>>) {
    let (u8, i8, i32, u16, u32) = (Word::U8, Word::I8, Word::I32, Word::U16, Word::U32);
    let word = LTy::Word;
    let of = |w: Word| [int(i128::from(w.bits()), LTy::Int), boolean(w.signed())];
    let two = |op: Prim, t: &LTy, gives: LTy| prim(op, vec![local("a", t.clone()), local("b", t.clone())], gives);
    let ab = |t: &LTy, check: DTy| vec![param("a", t.clone(), check.clone()), param("b", t.clone(), check)];
    let both = |name: &str, w: Word| func(name, ab(&word(w), DTy::Word(w)), two(Prim::IntBand, &word(w), word(w)));
    let wrap = |x: Expr, w: Word| {
        let [bits, signed] = of(w);
        prim(Prim::IntWrap, vec![x, bits, signed], word(w))
    };
    let wrapping = |op: Prim, w: Word, second: LTy| {
        let [bits, signed] = of(w);
        prim(op, vec![local("a", word(w)), local("b", second), bits, signed], word(w))
    };
    let decimal = LTy::Decimal { scale: 2 };
    let half_even = node(ExprKind::Variant { ty: ROUNDING, tag: 4 }, LTy::Named(ROUNDING));
    let exact = |x: Expr, scale: i128| prim(Prim::ExactOf, vec![x, int(scale, LTy::Int)], LTy::Exact);
    let taxed =
        prim(Prim::ExactMul, vec![exact(local("a", decimal.clone()), 2), exact(int(1075, LTy::Int), 3)], LTy::Exact);
    let taxed = prim(Prim::ExactRound, vec![taxed, int(2, LTy::Int), half_even], decimal.clone());
    let times = LTy::list(LTy::Time);
    let list = |xs: &[i128]| node(ExprKind::List(xs.iter().map(|n| int(*n, LTy::Time)).collect()), times.clone());
    let on_times = |op: Prim, more: Vec<Expr>| {
        let args = [vec![local("xs", times.clone())], more].concat();
        func(
            &op.name().replace('.', "_"),
            vec![param("xs", times.clone(), DTy::List(Box::new(DTy::Time)))],
            prim(op, args, LTy::Time),
        )
    };
    let doubled = |body: LambdaBody| {
        let params = vec![("x".to_string(), LTy::Time)];
        let l = Lambda { params, captures: Vec::new(), result: LTy::Time, body };
        node(ExprKind::Lambda(Box::new(l)), LTy::func(vec![LTy::Time], LTy::Time))
    };
    let twice = prim(Prim::IntMul, vec![local("x", LTy::Time), int(2, LTy::Int)], LTy::Time);
    // Past 9 it is 0, by a `return` of its own.
    let past = prim(Prim::IntGt, vec![local("x", LTy::Time), int(9, LTy::Time)], LTy::Bool);
    let early = |n: Expr| Block { stmts: vec![stmt(StmtKind::Return(Some(n)))], ty: LTy::Time, span: twice.span };
    let first = stmt(StmtKind::If { cond: past, then: early(int(0, LTy::Time)), els: None });
    let mut by_steps = early(twice.clone());
    by_steps.stmts.insert(0, first);
    let mut summed_by_steps = on_times(Prim::ListSumBy, vec![doubled(LambdaBody::Block(by_steps))]);
    summed_by_steps.info = info("sum_by_steps");
    let within = node(
        ExprKind::Range { lo: Box::new(int(40, LTy::Time)), hi: Box::new(int(60, LTy::Time)), inclusive: false },
        LTy::range(LTy::Time),
    );
    let within = prim(Prim::RangeHasOf, vec![within, local("a", LTy::Time)], LTy::Bool);
    let time = |n: i128, held: bool| (vec![int(n, LTy::Time)], Ok(boolean(held)));

    program(vec![
        (
            func("add", ab(&word(u8), DTy::Word(u8)), wrap(two(Prim::IntAdd, &word(u8), LTy::Int), u8)),
            numbers(&[word(u8), word(u8)], &word(u8), &[(&[250, 10], Ok(4)), (&[255, 1], Ok(0)), (&[1, 2], Ok(3))]),
        ),
        (
            func(
                "negated",
                vec![param("a", word(i8), DTy::Word(i8))],
                wrap(prim(Prim::IntNeg, vec![local("a", word(i8))], LTy::Int), i8),
            ),
            numbers(&[word(i8)], &word(i8), &[(&[-128], Ok(-128)), (&[5], Ok(-5))]),
        ),
        (
            func("product", ab(&word(i32), DTy::Word(i32)), wrapping(Prim::IntWrapMul, i32, word(i32))),
            numbers(
                &[word(i32), word(i32)],
                &word(i32),
                &[(&[65536, 65536], Ok(0)), (&[-3, 7], Ok(-21)), (&[2_147_483_647, 2], Ok(-2))],
            ),
        ),
        (
            func(
                "power",
                vec![param("a", word(u8), DTy::Word(u8)), param("b", LTy::Int, DTy::Int)],
                wrapping(Prim::IntWrapPow, u8, LTy::Int),
            ),
            numbers(
                &[word(u8), LTy::Int],
                &word(u8),
                &[(&[3, 5], Ok(243)), (&[3, 6], Ok(217)), (&[2, -1], Err("E-CLAIM"))],
            ),
        ),
        (
            func("low", vec![param("a", LTy::Int, DTy::Int)], wrap(local("a", LTy::Int), u16)),
            numbers(&[LTy::Int], &word(u16), &[(&[65537], Ok(1)), (&[-1], Ok(65535))]),
        ),
        (
            both("both", u32),
            numbers(&[word(u32), word(u32)], &word(u32), &[(&[12, 10], Ok(8)), (&[4_294_967_295, 7], Ok(7))]),
        ),
        (
            // A number below 0 has no bits here, though the machine would have some.
            both("both_signed", i8),
            numbers(&[word(i8), word(i8)], &word(i8), &[(&[5, 3], Ok(1)), (&[-1, 3], Err("E-TYPE-MISMATCH"))]),
        ),
        (
            func("sum", ab(&word(u8), DTy::Word(u8)), two(Prim::IntAdd, &word(u8), LTy::Int)),
            numbers(&[word(u8), word(u8)], &LTy::Int, &[(&[250, 10], Ok(260))]),
        ),
        (
            func("fitting", ab(&word(u8), DTy::Word(u8)), two(Prim::IntAdd, &word(u8), word(u8))),
            numbers(&[word(u8), word(u8)], &word(u8), &[(&[250, 10], Err("E-CLAIM")), (&[1, 2], Ok(3))]),
        ),
        (
            func("later", ab(&LTy::Time, DTy::Time), two(Prim::IntAdd, &LTy::Time, LTy::Time)),
            numbers(&[LTy::Time, LTy::Time], &LTy::Time, &[(&[40, 2], Ok(42))]),
        ),
        // 1.00 with 7.5% is 1.075, 3.00 is 3.225: both ties.
        (
            func("taxed", vec![param("a", decimal.clone(), DTy::Decimal { scale: 2 })], taxed),
            numbers(
                std::slice::from_ref(&decimal),
                &decimal,
                &[(&[1000], Ok(1075)), (&[100], Ok(108)), (&[300], Ok(322))],
            ),
        ),
        (
            on_times(Prim::ListSum, Vec::new()),
            vec![(vec![list(&[1, 2, 3])], Ok(int(6, LTy::Time))), (vec![list(&[])], Ok(int(0, LTy::Time)))],
        ),
        (on_times(Prim::ListMax, Vec::new()), vec![(vec![list(&[3, 9, 2])], Ok(int(9, LTy::Time)))]),
        (
            on_times(Prim::ListSumBy, vec![doubled(LambdaBody::Expr(twice.clone()))]),
            vec![(vec![list(&[1, 2, 10])], Ok(int(26, LTy::Time)))],
        ),
        (summed_by_steps, vec![(vec![list(&[1, 2, 10])], Ok(int(6, LTy::Time)))]),
        (
            func("within", vec![param("a", LTy::Time, DTy::Time)], within),
            vec![time(39, false), time(40, true), time(59, true), time(60, false)],
        ),
        (
            func(
                "shown",
                vec![param("a", decimal.clone(), DTy::Decimal { scale: 2 })],
                node(ExprKind::Interp(vec![Part::Show(local("a", decimal.clone()))]), LTy::Text),
            ),
            vec![(vec![int(-5, decimal.clone())], Ok(text("-0.05")))],
        ),
    ])
}

/// What a declared type with bounds or a size lets through, and what it does not.
pub fn declared() -> Result<(Lir, Vec<End<'static>>), &'static str> {
    let usd = Currency::named("USD").ok_or("no USD")?;
    let usd = Dim::product([(DimAtom::Cur(usd), 1)]).map_err(|_| "no unit of USD")?;
    let boxed = |t: DTy| Box::new(t);
    let decimal = |t: DTy| DTy::Qty(Box::new(t), usd.clone());
    let price = LTy::Qty(Box::new(LTy::Decimal { scale: 2 }), usd.clone());
    let (u8, float) = (LTy::Word(Word::U8), |x: f64| node(ExprKind::Float(F64::new(x)), LTy::Float));
    let ratio = |inclusive| DTy::FloatRange { of: boxed(DTy::Float), lo: F64::new(0.0), hi: F64::new(1.0), inclusive };
    let between = |of: DTy, lo, hi, inclusive| DTy::Between { of: boxed(of), lo, hi, inclusive };
    let len = |of: DTy, lo, hi| DTy::Len { of: boxed(of), lo, hi };
    let bytes = |b: &[u8]| node(ExprKind::Bytes(b.to_vec()), LTy::Bytes);
    let ints = |n: i128| node(ExprKind::List((0..n).map(|i| int(i, LTy::Int)).collect()), LTy::list(LTy::Int));
    let time = |n| int(n, LTy::Time);

    let types: Vec<(DTy, LTy, Vec<Expr>, Vec<Expr>)> = vec![
        (between(DTy::Time, 40, 60, true), LTy::Time, vec![time(40), time(60)], vec![time(39), time(61)]),
        (between(DTy::Time, 40, 60, false), LTy::Time, vec![time(59)], vec![time(60)]),
        (between(DTy::Word(Word::U8), 1, 9, true), u8.clone(), vec![int(9, u8.clone())], vec![int(0, u8.clone())]),
        (
            between(decimal(DTy::Decimal { scale: 2 }), 0, 500, true),
            price.clone(),
            vec![int(500, price.clone())],
            vec![int(501, price.clone()), int(-1, price)],
        ),
        (ratio(true), LTy::Float, vec![float(0.0), float(1.0)], vec![float(-0.1), float(1.1), float(f64::NAN)]),
        (ratio(false), LTy::Float, vec![float(0.5)], vec![float(1.0), float(f64::NAN)]),
        // A size is in code points.
        (len(DTy::Text, 1, 2), LTy::Text, vec![text("é😀")], vec![text(""), text("abc")]),
        (len(DTy::Bytes, 2, 2), LTy::Bytes, vec![bytes(b"ab")], vec![bytes(b"a"), bytes(b"abc")]),
        (len(DTy::List(boxed(DTy::Int)), 0, 3), LTy::list(LTy::Int), vec![ints(3)], vec![ints(4)]),
    ];
    let takes = |(i, (check, ty, good, bad)): (usize, (DTy, LTy, Vec<Expr>, Vec<Expr>))| {
        let good = good.into_iter().map(|x| (vec![x], Ok(boolean(true))));
        let cases = good.chain(bad.into_iter().map(|x| (vec![x], Err("E-CLAIM")))).collect();
        (func(&format!("takes{i}"), vec![param("x", ty, check)], boolean(true)), cases)
    };
    Ok(program(types.into_iter().enumerate().map(takes).collect()))
}

/// Reads and writes in an array: outside is a broken claim, no failure.
pub fn arrays() -> (Lir, Vec<End<'static>>) {
    let array = |of: LTy, n| LTy::Array(Box::new(of), n);
    let regs = array(LTy::Word(Word::U16), 3);
    let word = |n| int(n, LTy::Word(Word::U16));
    let list = |xs: &[i128]| {
        let ty = array(LTy::Word(Word::U16), xs.len() as u64);
        node(ExprKind::List(xs.iter().map(|n| word(*n)).collect()), ty)
    };
    let filled = prim(Prim::ArrayFill, vec![word(1), int(3, LTy::Int)], regs.clone());
    let place = Place {
        root: PlaceRoot::Local("regs".into()),
        path: vec![PlaceStep::ArrayIndex(local("i", LTy::Int))],
        ty: LTy::Word(Word::U16),
        check: None,
        trusted: false,
        key: None,
        around: Vec::new(),
    };
    // `var rows = [[1], [2]]; rows[i].insert(0, 5); return rows;`: read, changed and stored whole.
    let ints = LTy::list(LTy::Int);
    let row = |xs: &[i128]| node(ExprKind::List(xs.iter().map(|n| int(*n, LTy::Int)).collect()), ints.clone());
    let all = array(ints.clone(), 2);
    let rows = |of: Vec<Expr>| node(ExprKind::List(of), all.clone());
    let one = Place { root: PlaceRoot::Local("rows".into()), ty: ints.clone(), ..place.clone() };
    let args = vec![int(0, LTy::Int), int(5, LTy::Int)];
    let value = rows(vec![row(&[1]), row(&[2])]);
    let inserted = block(
        vec![
            stmt(StmtKind::Let { name: "rows".into(), mutable: true, ty: all.clone(), check: None, value }),
            stmt(StmtKind::Mutate { place: one, op: Prim::ListInsert, args, was: None }),
            stmt(StmtKind::Return(Some(local("rows", all.clone())))),
        ],
        all.clone(),
    );
    let written = block(
        vec![
            stmt(StmtKind::Let { name: "regs".into(), mutable: true, ty: regs.clone(), check: None, value: filled }),
            stmt(StmtKind::Assign { place, value: word(9) }),
            stmt(StmtKind::Return(Some(local("regs", regs.clone())))),
        ],
        regs.clone(),
    );
    let i = || vec![param("i", LTy::Int, DTy::Int)];
    let read = prim(Prim::ArrayIndex, vec![list(&[5, 6]), local("i", LTy::Int)], LTy::Word(Word::U16));
    let at = |n: i128, gives: Result<Expr, &'static str>| (vec![int(n, LTy::Int)], gives);
    program(vec![
        (
            func("written", i(), written),
            vec![at(1, Ok(list(&[1, 9, 1]))), at(3, Err("E-CLAIM")), at(-1, Err("E-CLAIM"))],
        ),
        (func("inserted", i(), inserted), vec![at(1, Ok(rows(vec![row(&[1]), row(&[5, 2])]))), at(2, Err("E-CLAIM"))]),
        (func("read", i(), read), vec![at(1, Ok(word(6))), at(2, Err("E-CLAIM"))]),
    ])
}
