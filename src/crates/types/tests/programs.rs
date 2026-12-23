//! Every program of the repository is typed, whole and without a mistake, and none of thousands with one operand
//! replaced by a value of another type is.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_ir::{BinOp, Callee, CmpOp, Expr, ExprKind, LibPath, Program, load_project, load_texts, read_project};
use spec_lang_types::{Type, infer};
use std::sync::atomic::{AtomicUsize, Ordering};
use support::{expressions, projects};

#[test]
fn every_expression_of_every_program_has_a_type() {
    for dir in projects() {
        let p = load_project(&dir).unwrap_or_else(|e| panic!("{}", e.render()));
        let (typed, errors) = infer(&p);
        assert!(errors.is_empty(), "{}: {errors:#?}", dir.display());
        for e in expressions(&p) {
            assert!(typed.ty(e).is_some(), "{} has no type", p.location(e.span));
        }
    }
}

/// The operands of `e`: the value of each is used as what it is, so one of another type is a mistake.
fn operands<'a>(p: &Program, e: &'a Expr) -> Vec<&'a Expr> {
    match &e.kind {
        ExprKind::Unary(_, x) => vec![x],
        ExprKind::Binary(op, l, r) if *op != BinOp::Div => vec![l, r],
        ExprKind::Compare(first, rest) => {
            let all: Vec<&Expr> = std::iter::once(&**first).chain(rest.iter().map(|(_, x)| x)).collect();
            // `x in t` asks a collection or a Text, so another collection is no mistake.
            if rest.iter().any(|(op, _)| *op == CmpOp::In) {
                return Vec::new();
            }
            // What an empty collection is of, the other side says.
            if all.iter().any(|x| holds_nothing(x)) { Vec::new() } else { all }
        }
        ExprKind::If { cond, .. } => vec![cond],
        ExprKind::Index { key, .. } => vec![key],
        // What a type parameter stands for, the arguments say: one of another type is another call.
        ExprKind::Call { callee: Callee::Fn(f), .. } if !p.func(*f).generics.is_empty() => Vec::new(),
        ExprKind::Call { callee: Callee::Record(t), .. } if !p.ty(*t).generics.is_empty() => Vec::new(),
        ExprKind::Call { callee: Callee::Fn(_) | Callee::Rule(_) | Callee::Record(_), args, .. } => {
            args.iter().flatten().collect()
        }
        _ => Vec::new(),
    }
}

fn holds_nothing(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::List(items) | ExprKind::SetOf(items) | ExprKind::Tuple(items) => {
            (items.is_empty() && !matches!(e.kind, ExprKind::Tuple(_))) || items.iter().any(holds_nothing)
        }
        ExprKind::MapOf(pairs) => pairs.is_empty() || pairs.iter().any(|(k, v)| holds_nothing(k) || holds_nothing(v)),
        ExprKind::Call { args, .. } => args.iter().flatten().any(holds_nothing),
        ExprKind::Variant { .. } => true,
        _ => false,
    }
}

/// Values no two of which are of one type, each with whether it is a `t`: a `7` may be any number without a unit.
fn values(t: &Type) -> [(&'static str, bool); 5] {
    let number = match t {
        Type::Int(_) | Type::Word(_) => true,
        Type::Decimal(_, unit) | Type::Float(unit) => unit.is_none(),
        _ => false,
    };
    [
        ("7", number),
        ("\"zz\"", *t == Type::Text),
        ("true", *t == Type::Bool),
        ("(1, true)", matches!(t, Type::Tuple(_))),
        ("Some(\"a\")", matches!(t, Type::Option(_))),
    ]
}

struct Mutant {
    file: usize,
    from: usize,
    to: usize,
    value: &'static str,
}

/// One in so many mutants is tried; a prime, so that every kind of operand and every value has its turn.
const EVERY: usize = 7;

#[test]
fn no_operand_can_be_of_another_type() {
    let mut tried = 0;
    for dir in projects() {
        let libs = LibPath::for_project(&dir);
        let texts = read_project(&dir).unwrap();
        let p = load_texts(&dir, &texts, &libs).unwrap_or_else(|e| panic!("{}", e.render()));
        let typed = infer(&p).0;
        let paths: Vec<_> = texts.keys().collect();
        let mut mutants = Vec::new();
        for e in expressions(&p).into_iter().flat_map(|e| operands(&p, e)) {
            let (Some(t), file) = (typed.ty(e), e.span.file.0 as usize) else { panic!("an operand without a type") };
            // What a use of a kind stands for has operands in the file of the kind, which may be a library's.
            if file >= paths.len() {
                continue;
            }
            let mutant = |value| Mutant { file, from: e.span.lo as usize, to: e.span.hi as usize, value };
            mutants.extend(values(t).into_iter().filter(|(_, same)| !same).map(|(value, _)| mutant(value)));
        }
        let mutants: Vec<Mutant> = mutants.into_iter().step_by(EVERY).collect();
        tried += mutants.len();
        let next = AtomicUsize::new(0);
        let work = || {
            while let Some(m) = mutants.get(next.fetch_add(1, Ordering::Relaxed)) {
                let mut changed = texts.clone();
                let text = changed.get_mut(paths[m.file]).unwrap();
                let was = text[m.from..m.to].to_string();
                text.replace_range(m.from..m.to, m.value);
                // What is no program any more is refused already.
                if let Ok(p) = load_texts(&dir, &changed, &libs) {
                    let line = text_line(&texts[paths[m.file]], m.from);
                    assert!(
                        !infer(&p).1.is_empty(),
                        "{} {}: `{was}` may be `{}` in `{line}`",
                        dir.display(),
                        paths[m.file].display(),
                        m.value
                    );
                }
            }
        };
        std::thread::scope(|s| {
            let jobs = std::thread::available_parallelism().map_or(1, usize::from);
            (0..jobs.min(mutants.len())).for_each(|_| {
                s.spawn(work);
            });
        });
    }
    assert!(tried > 3000, "only {tried} mutants");
}

fn text_line(text: &str, at: usize) -> &str {
    let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
    text[from..].lines().next().unwrap_or_default().trim()
}
