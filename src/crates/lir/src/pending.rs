//! Forms of the LIR a printer may not say yet, each as the `E-UNSUPPORTED` it answers with: a program that uses one is
//! refused by name, never printed without its meaning. Each printer has its own list and calls [`refuse`] before it
//! prints. A printer that learns a form takes its line out of that list; a form every printer has leaves this file.

use crate::Lir;
use crate::manifest::{Note, NoteValue};
use crate::node::*;
use crate::prim::Prim;
use crate::program::*;
use crate::ty::{DTy, LTy};
use crate::walk;
use spec_lang_diag::Diag;
use spec_lang_ir::{RuleKind, TypeId};
use spec_lang_syntax::Span;

/// One form: where a program uses it.
pub type Form = fn(&Lir) -> Vec<Diag>;

/// What a printer writes where it has nothing to write for a type or a node yet. [`refuse`] has answered before anyone
/// reads it; if a printer's list misses the form, what it prints names nothing, so it does not run.
pub const UNPRINTED: &str = "unprinted";

/// What a printer that does not have `forms` answers to a program.
pub fn refuse(lir: &Lir, forms: &[Form]) -> Result<(), Vec<Diag>> {
    let found: Vec<Diag> = forms.iter().flat_map(|f| f(lir)).collect();
    if found.is_empty() { Ok(()) } else { Err(found) }
}

/// What a node is, for whoever refuses it.
pub fn name(e: &ExprKind) -> &'static str {
    match e {
        ExprKind::Unit => "`()`",
        ExprKind::Bool(_) => "a Bool",
        ExprKind::Int(_) => "an Int",
        ExprKind::Float(_) => "a Float",
        ExprKind::Text(_) => "a Text",
        ExprKind::Bytes(_) => "a literal of bytes",
        ExprKind::Interp(_) => "a Text with values in it",
        ExprKind::Local(_) => "a local",
        ExprKind::Const(_) => "a constant",
        ExprKind::State(_) => "a state",
        ExprKind::Variant { .. } => "a variant",
        ExprKind::Some(_) => "`Some`",
        ExprKind::None => "`none`",
        ExprKind::Construct { .. } => "a constructor",
        ExprKind::CallFn { .. } => "a call of a `fn`",
        ExprKind::CallRule { .. } => "a call of a rule",
        ExprKind::Effect { .. } => "a call of a library",
        ExprKind::EffectRead { .. } => "a value of a library",
        ExprKind::Prim { .. } => "a primitive",
        ExprKind::Lambda(_) => "a lambda",
        ExprKind::CallLambda { .. } => "a call of a function value",
        ExprKind::Field { .. } | ExprKind::VariantField { .. } => "a field",
        ExprKind::WorldState { .. } => "a state of a world",
        ExprKind::EventArg { .. } => "an argument of a traced call",
        ExprKind::With { .. } => "`.with(..)`",
        ExprKind::Is { .. } => "`.is(..)`",
        ExprKind::If { .. } => "`if`",
        ExprKind::Logic { .. } => "`&&`, `||` or `implies`",
        ExprKind::Compare { .. } => "a comparison",
        ExprKind::Else { .. } => "`else`",
        ExprKind::Fail { .. } => "`fail`",
        ExprKind::TryCall(_) => "`try_call`",
        ExprKind::Match { .. } => "`match`",
        ExprKind::Block(_) => "a block",
        ExprKind::Hole(_) => "a hole",
        ExprKind::Tuple(_) => "a tuple",
        ExprKind::List(_) => "a List",
        ExprKind::SetOf(_) => "a Set",
        ExprKind::MapOf(_) => "a Map",
        ExprKind::Range { .. } => "a range",
        ExprKind::Project { .. } => "a name bound by `.is(..)`",
        ExprKind::Cast(_) => "a value under another type",
        ExprKind::Emit { .. } => "an `emit`",
        ExprKind::Start { .. } => "the start of a task",
        ExprKind::Step { .. } => "a step of a task",
        ExprKind::Await { .. } => "a call of a task that has a run of its own",
        ExprKind::Look { .. } => "a read of state in a task",
        ExprKind::All { .. } => "`all`",
        ExprKind::Race { .. } => "`race`",
        ExprKind::Engine { .. } => "an operation of the clock, the queue or chance",
        ExprKind::Liveness { .. } => "`eventually` or `within`",
        ExprKind::ToData(_) | ExprKind::FromData { .. } => "a value as `Data`",
        ExprKind::Iter { .. } => "one pass over a collection",
    }
}

// ---- types ----

/// `Time`.
pub fn times(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Time`", |t| matches!(t, LTy::Time))
}

/// `Decimal`, `Money`, and a decimal nobody has rounded.
pub fn decimals(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Decimal`", |t| matches!(t, LTy::Decimal { .. } | LTy::Exact))
}

/// `u8 .. i64`.
pub fn words(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a machine word", |t| matches!(t, LTy::Word(_)))
}

pub fn ids(lir: &Lir) -> Vec<Diag> {
    typed(lir, "an `Id`", |t| matches!(t, LTy::Id(_)))
}

pub fn dates(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Date`", |t| matches!(t, LTy::Date))
}

pub fn urls(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Url`", |t| matches!(t, LTy::Url))
}

pub fn tokens(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Token`", |t| matches!(t, LTy::Token))
}

pub fn regexes(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Regex`", |t| matches!(t, LTy::Regex))
}

pub fn floats(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a `Float`", |t| matches!(t, LTy::Float))
}

pub fn bytes(lir: &Lir) -> Vec<Diag> {
    typed(lir, "`Bytes`", |t| matches!(t, LTy::Bytes))
}

/// A value whose type travels with it.
pub fn data(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a value as `Data`", |t| matches!(t, LTy::Data))
}

/// A number with a unit.
pub fn units(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a number with a unit", |t| matches!(t, LTy::Qty(..)))
}

/// A range used as a value, of anything but `Int`.
pub fn ranges(lir: &Lir) -> Vec<Diag> {
    typed(lir, "a range of a type that is not Int", |t| matches!(t, LTy::Range(of) if **of != LTy::Int))
}

/// `40ms..=60ms` as a type.
pub fn ranged(lir: &Lir) -> Vec<Diag> {
    declared(lir, "a type that is a range of anything but Int", |t| {
        matches!(t, DTy::Between { .. } | DTy::FloatRange { .. })
    })
}

/// A place that keeps a `Decimal` with all its digits.
pub fn unrounded(lir: &Lir) -> Vec<Diag> {
    declared(lir, "a place for a `Decimal` that nobody rounds", |t| matches!(t, DTy::Exact))
}

/// An array of more bytes than [`MOST_IN_PLACE`], for a language that lays its items out in the value itself: there a
/// local of it lies on the stack.
pub fn large_arrays(lir: &Lir) -> Vec<Diag> {
    let what = format!("an array of more than {}KiB, which would lie on the stack", MOST_IN_PLACE / 1024);
    typed(lir, &what, |t| matches!(t, LTy::Array(..)) && in_place(lir, t, &mut Vec::new()) > MOST_IN_PLACE)
}

const MOST_IN_PLACE: u64 = 64 * 1024;

/// How many bytes a value of `t` takes where it stands, about: what it holds elsewhere counts as what points there.
fn in_place(lir: &Lir, t: &LTy, inside: &mut Vec<TypeId>) -> u64 {
    match t {
        LTy::Unit | LTy::Bool => 1,
        LTy::Word(w) => u64::from(w.bits() / 8),
        LTy::Array(of, n) => in_place(lir, of, inside).saturating_mul(*n),
        LTy::Tuple(ts) => ts.iter().fold(0, |sum, t| in_place(lir, t, inside).saturating_add(sum)),
        LTy::Named(id) if !inside.contains(id) => {
            inside.push(*id);
            let mut fields =
                |fs: &[Field]| fs.iter().fold(0, |sum, f| in_place(lir, &f.ty, inside).saturating_add(sum));
            let size = match &lir.ty(*id).def {
                TypeDef::Record { fields: fs } => fields(fs),
                TypeDef::Sum { variants } => variants.iter().map(|v| fields(&v.fields)).max().unwrap_or(0),
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => 0,
            };
            inside.pop();
            size
        }
        _ => 32,
    }
}

/// `Text[1..=500]`, `Bytes[16]`.
pub fn sized(lir: &Lir) -> Vec<Diag> {
    declared(lir, "a type with a size", |t| matches!(t, DTy::Len { .. }))
}

/// A parameter that is a function.
pub fn functions(lir: &Lir) -> Vec<Diag> {
    declared(lir, "a parameter that is a function", |t| matches!(t, DTy::Func(..)))
}

// ---- nodes ----

/// `try_call(x)`, and what it gives.
pub fn try_calls(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::TryCall(_)))
}

/// A name bound by `.is(..)`.
pub fn projections(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::Project { .. }))
}

/// Steps of a task, `all`, `race`.
pub fn steps(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| {
        matches!(e, ExprKind::Step { .. } | ExprKind::Look { .. } | ExprKind::All { .. } | ExprKind::Race { .. })
    })
}

/// A call, by a task, of one that has a run of its own.
pub fn awaits(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::Await { .. }))
}

/// The same number or text under another type.
pub fn casts(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::Cast(_)))
}

/// Operations of core, which the kernel performs, and an `emit` or a `start` that nobody expanded.
pub fn engine(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::Engine { .. } | ExprKind::Emit { .. } | ExprKind::Start { .. }))
}

/// `run.attempt`, `run.due`, `run.key`.
pub fn run_facts(lir: &Lir) -> Vec<Diag> {
    let is = |e: &Expr| matches!(e.kind, ExprKind::Engine { op, .. } if op.is_of_a_run());
    exprs(lir, "what a task asks of its run", is)
}

/// A step of a task that is done for whoever called the task, and names no caller itself.
pub fn steps_on_behalf(lir: &Lir) -> Vec<Diag> {
    exprs(lir, "a step of a task that writes rows for who called it", |e| match &e.kind {
        ExprKind::Step { call, .. } => {
            matches!(call.kind, ExprKind::CallRule { rule, .. } if lir.rule(rule).on_behalf.is_some())
        }
        ExprKind::CallRule { rule, .. } => {
            let called = lir.rule(*rule);
            called.kind == RuleKind::Task && called.on_behalf.is_some()
        }
        _ => false,
    })
}

/// `eventually` and `within`, and the time of a state of a trace.
pub fn liveness(lir: &Lir) -> Vec<Diag> {
    let mut all = nodes(lir, |e| matches!(e, ExprKind::Liveness { .. }));
    all.extend(prims(lir, |p| matches!(p, Prim::WorldAt)));
    all
}

/// `ToData` and `FromData`.
pub fn conversions(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::ToData(_) | ExprKind::FromData { .. }))
}

/// What the optimiser makes of a chain of `list.*`.
pub fn passes(lir: &Lir) -> Vec<Diag> {
    nodes(lir, |e| matches!(e, ExprKind::Iter { .. }))
}

/// A `match` whose arms are statements.
pub fn match_statements(lir: &Lir) -> Vec<Diag> {
    statements(lir, |s| matches!(s, StmtKind::Match { .. }).then_some("a `match` whose arms are statements"))
}

/// A write inside an array.
pub fn array_places(lir: &Lir) -> Vec<Diag> {
    statements(lir, |s| match s {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => {
            place.path.iter().any(|x| matches!(x, PlaceStep::ArrayIndex(_))).then_some("a write inside an array")
        }
        _ => None,
    })
}

/// A pattern of a record.
pub fn record_patterns(lir: &Lir) -> Vec<Diag> {
    patterns(lir, "a pattern of a record", |s| {
        let path = match s {
            PatStep::Tag { path, .. }
            | PatStep::Event { path, .. }
            | PatStep::Error { path, .. }
            | PatStep::Equals { path, .. }
            | PatStep::Within { path, .. }
            | PatStep::Bind { path, .. } => path.as_slice(),
            PatStep::Never => &[],
        };
        path.iter().any(|p| matches!(p, PathStep::Field { .. }))
    })
}

/// An error's name in `Err(..)`.
pub fn error_patterns(lir: &Lir) -> Vec<Diag> {
    patterns(lir, "a pattern that names an error", |s| matches!(s, PatStep::Error { .. }))
}

/// A pattern that is a range.
pub fn range_patterns(lir: &Lir) -> Vec<Diag> {
    patterns(lir, "a pattern that is a range", |s| matches!(s, PatStep::Within { .. }))
}

// ---- primitives ----

/// The low bits of a number, wrapping, and counting them.
pub fn bit_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| {
        matches!(
            p,
            Prim::IntWrap
                | Prim::IntWrapMul
                | Prim::IntWrapPow
                | Prim::IntTrailingZeros
                | Prim::IntLeadingZeros
                | Prim::IntCountOnes
        )
    })
}

/// `a shl n`, `a shr n` of a word.
pub fn shifts(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::IntWrapShl | Prim::IntWrapShr))
}

/// `int.div_round`: a quotient and how to round it.
pub fn rounding(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::IntDivRound))
}

/// `int.split`: the parts of an amount.
pub fn splits(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::IntSplit))
}

/// `exact.*`, but its clamp.
pub fn exact_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("exact.") && p != Prim::ExactClamp)
}

/// `float.*`, but its clamp and its exact value.
pub fn float_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("float.") && !matches!(p, Prim::FloatClamp | Prim::FloatExact))
}

/// `exact.clamp`, `float.clamp`.
pub fn clamps(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::ExactClamp | Prim::FloatClamp))
}

/// `float.exact`: money by a rate.
pub fn rates(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::FloatExact))
}

/// `bytes.*`.
pub fn bytes_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("bytes."))
}

/// `date.*`.
pub fn date_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("date."))
}

/// `url.*`.
pub fn url_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("url."))
}

/// `array.*`.
pub fn array_prims(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| p.name().starts_with("array."))
}

/// `Atomic[T]` and `atomic.*`.
pub fn atomics(lir: &Lir) -> Vec<Diag> {
    let held = typed(lir, "an `Atomic`", |t| matches!(t, LTy::Atomic(_)));
    held.into_iter().chain(prims(lir, |p| p.name().starts_with("atomic."))).collect()
}

/// `map.entries`.
pub fn map_entries(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::MapEntries))
}

/// `text.matches`.
pub fn matches_prim(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::TextMatches))
}

/// `x in lo..=hi` over anything but `Int`.
pub fn range_has(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::RangeHasOf))
}

/// `data.field`.
pub fn data_field(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::DataField))
}

/// `step.at`.
pub fn step_time(lir: &Lir) -> Vec<Diag> {
    prims(lir, |p| matches!(p, Prim::StepAt))
}

// ---- declarations ----

/// `@place(x)`.
pub fn places(lir: &Lir) -> Vec<Diag> {
    declared_so(lir, |i| i.place.as_ref().map(|_| "`@place`"))
}

/// The notes of libraries on a declaration.
pub fn notes(lir: &Lir) -> Vec<Diag> {
    declared_so(lir, |i| (!i.notes.is_empty()).then_some("a note of a library on a declaration"))
}

/// `@pre`, `@post`, `old`.
pub fn contracts(lir: &Lir) -> Vec<Diag> {
    let fns = lir.fns.iter().flat_map(|f| f.pre.iter().chain(&f.post));
    let rules = lir.rules.iter().flat_map(|r| r.pre.iter().chain(&r.post));
    fns.chain(rules).map(|c| refused(c.span, "`@pre` and `@post`")).collect()
}

/// `@access`, on a rule and on a `query`.
pub fn access(lir: &Lir) -> Vec<Diag> {
    guards(lir, "`@access`", |g| g.kind == GuardKind::Access)
}

/// Who may take the edge of a flow.
pub fn edges(lir: &Lir) -> Vec<Diag> {
    guards(lir, "who may move a `flow`", |g| g.kind == GuardKind::Edge)
}

/// A guard whose error has data.
pub fn guard_data(lir: &Lir) -> Vec<Diag> {
    guards(lir, "the data of a guard's error", |g| !g.error.args.is_empty())
}

/// `@idempotent`.
pub fn replays(lir: &Lir) -> Vec<Diag> {
    lir.rules.iter().filter_map(|r| r.replay.as_ref()).map(|x| refused(x.key.span, "`@idempotent`")).collect()
}

/// `@memo`.
pub fn memos(lir: &Lir) -> Vec<Diag> {
    lir.fns.iter().filter(|f| f.memo.is_some()).map(|f| of(&f.info, "`@memo`")).collect()
}

/// Events, timers, deadlines and tasks: whatever waits.
pub fn kernel(lir: &Lir) -> Vec<Diag> {
    let events = lir.events.iter().map(|e| of(&e.info, "an `event`"));
    let falls_due = |f: &&Flow| f.edges.iter().any(|e| e.after.is_some());
    let flows = lir.flows.iter().filter(falls_due).map(|f| of(&f.info, "`after` on an `@edge`"));
    let tasks = lir.rules.iter().filter(|r| r.kind == RuleKind::Task).map(|r| of(&r.info, "a `task`"));
    let timers =
        lir.kernel.iter().flat_map(|k| &k.timers).map(|t| of(&lir.rule(t.rule).info, "a trigger that is a timer"));
    let found: Vec<Diag> = events.chain(flows).chain(tasks).chain(timers).collect();
    match (&lir.kernel, found.is_empty()) {
        (Some(k), true) => vec![of(&lir.state(k.now).info, "a program that reads the clock")],
        _ => found,
    }
}

/// `@mmio`.
pub fn devices(lir: &Lir) -> Vec<Diag> {
    lir.states.iter().filter(|s| s.role == StateRole::Device).map(|s| of(&s.info, "a device")).collect()
}

/// The owned values of a type.
pub fn ledgers(lir: &Lir) -> Vec<Diag> {
    let ledgers = lir.states.iter().filter(|s| matches!(s.role, StateRole::Ledger(_)));
    ledgers.map(|s| of(&s.info, "a type whose values are owned")).collect()
}

/// `Replicated[T, eventual]`.
pub fn replicated(lir: &Lir) -> Vec<Diag> {
    lir.states.iter().filter(|s| s.level.is_some()).map(|s| of(&s.info, "a replicated state")).collect()
}

/// `@given(tasks[1] -> t)`.
pub fn given_places(lir: &Lir) -> Vec<Diag> {
    given(
        lir,
        "a place inside a state in `@given`",
        |g| matches!(g, Given::Place { place, .. } if place.whole_state().is_none()),
    )
}

/// `@given(two_lamps, front_door)`: a test behind another item.
pub fn given_joins(lir: &Lir) -> Vec<Diag> {
    given(lir, "a test after another item of a `@given`", |g| matches!(g, Given::Join { .. }))
}

/// `@given(add(1))`, of a rule. What a test says of its world, `clock.at(9h)`, it may say there.
pub fn given_calls(lir: &Lir) -> Vec<Diag> {
    given(lir, "a call in `@given`", |g| matches!(g, Given::Do(e) if !matches!(e.kind, ExprKind::Engine { .. })))
}

/// The traces of a law that start from its `@given`.
pub fn law_starts(lir: &Lir) -> Vec<Diag> {
    lir.laws.iter().filter(|l| !l.given.is_empty()).map(|l| of(&l.info, "the `@given` of a law")).collect()
}

/// A law without a trace.
pub fn value_laws(lir: &Lir) -> Vec<Diag> {
    lir.laws.iter().filter(|l| l.trace.is_none()).map(|l| of(&l.info, "a law without a trace")).collect()
}

/// A law that is asked of traces with planned faults too.
pub fn planned_faults(lir: &Lir) -> Vec<Diag> {
    let what = "a law whose tasks call the outside: its traces with planned faults";
    lir.laws.iter().filter(|l| !l.calls_out.is_empty()).map(|l| of(&l.info, what)).collect()
}

/// A law over two traces in which not only calls happen: what waits, falls due, comes twice or stops is in both.
pub fn compared_worlds(lir: &Lir) -> Vec<Diag> {
    let what = "a law over two traces in which more happens than calls";
    lir.laws.iter().filter(|l| l.beside.is_some() && !l.only_calls()).map(|l| of(&l.info, what)).collect()
}

/// `Page[Score]`, where `Score` has a claim: it asks more of the values of `Page[Int]` ([`TypeDecl::view_of`]).
pub fn views(lir: &Lir) -> Vec<Diag> {
    let views = lir.types.iter().filter(|t| t.view_of.is_some());
    views.map(|t| of(&t.info, "a generic type with an argument that has a claim")).collect()
}

/// A law about time or a crash.
pub fn laws(lir: &Lir) -> Vec<Diag> {
    let what = |l: &Law| {
        if l.crash {
            Some("a law about a crash")
        } else if l.timed || !l.deadlines.is_empty() || l.caused != l.traced {
            Some("a law in whose trace time passes")
        } else {
            None
        }
    };
    lir.laws.iter().filter_map(|l| what(l).map(|w| of(&l.info, w))).collect()
}

/// An operation that takes any argument, or that the kernel performs.
pub fn operations(lir: &Lir) -> Vec<Diag> {
    let mut used: Vec<(Span, &'static str)> = Vec::new();
    walk::program_exprs(lir, &mut |e| {
        let (ExprKind::Effect { handler, op, .. } | ExprKind::EffectRead { handler, op, .. }) = &e.kind else { return };
        let op = &lir.handler(*handler).ops[*op as usize];
        if op.open {
            used.push((e.span, "an operation that takes any argument"));
        } else if op.native.is_some() {
            used.push((e.span, "an operation of the kernel"));
        }
    });
    used.into_iter().map(|(at, what)| refused(at, what)).collect()
}

/// An argument of a library's note that is a list, an expression, a truth or a name of the library.
pub fn note_values(lir: &Lir) -> Vec<Diag> {
    let plain = |n: &Note| n.args.iter().all(|a| plain_value(&a.value));
    let rules = lir.rules.iter().filter(|r| !r.triggers.iter().all(plain));
    let rules = rules.map(|r| of(&r.info, "this argument of a trigger"));
    let apps = lir.apps.iter().filter(|a| !a.notes.iter().all(plain));
    rules.chain(apps.map(|a| refused(a.span, "this argument of an app's note"))).collect()
}

fn plain_value(v: &NoteValue) -> bool {
    match v {
        NoteValue::Int(_) | NoteValue::Text(_) | NoteValue::Quantity { .. } => true,
        NoteValue::Variant { args, .. } => args.iter().all(|a| plain_value(&a.value)),
        NoteValue::Bool(_) | NoteValue::Name(_) | NoteValue::List(_) | NoteValue::Expr(_) => false,
    }
}

// ---- finding them ----

fn of(info: &Info, what: &str) -> Diag {
    refused(info.span, what).with_decl(&info.qualified)
}

fn declared_so(lir: &Lir, what: fn(&Info) -> Option<&'static str>) -> Vec<Diag> {
    infos(lir).filter_map(|i| what(i).map(|w| of(i, w))).collect()
}

/// What every declaration says of itself.
pub(crate) fn infos(lir: &Lir) -> impl Iterator<Item = &Info> {
    let infos = lir.types.iter().map(|t| &t.info).chain(lir.consts.iter().map(|c| &c.info));
    let infos = infos.chain(lir.states.iter().map(|s| &s.info)).chain(lir.fns.iter().map(|f| &f.info));
    let infos = infos.chain(lir.rules.iter().map(|r| &r.info)).chain(lir.events.iter().map(|e| &e.info));
    infos.chain(lir.tests.iter().map(|t| &t.info)).chain(lir.laws.iter().map(|l| &l.info))
}

fn guards(lir: &Lir, what: &str, is: fn(&Guard) -> bool) -> Vec<Diag> {
    let all = lir.fns.iter().flat_map(|f| &f.guards).chain(lir.rules.iter().flat_map(|r| &r.guards));
    all.filter(|g| is(g)).map(|g| refused(g.span, what)).collect()
}

fn given(lir: &Lir, what: &str, is: fn(&Given) -> bool) -> Vec<Diag> {
    lir.tests.iter().filter(|t| t.given.iter().any(is)).map(|t| of(&t.info, what)).collect()
}

fn refused(span: Span, what: &str) -> Diag {
    Diag::unsupported(span, format!("this printer does not print {what}"))
}

/// The first expression of each declaration of a type like this, and each declaration that holds one.
fn typed(lir: &Lir, what: &str, is: impl Fn(&LTy) -> bool) -> Vec<Diag> {
    fn inside(t: &LTy, is: &dyn Fn(&LTy) -> bool) -> bool {
        is(t) || t.inside().into_iter().any(|t| inside(t, is))
    }
    let mut out = Vec::new();
    declarations(lir, &mut |at, decl, t, _| {
        if t.is_some_and(|t| inside(t, &is)) {
            out.push(refused(at, what).with_decl(decl));
        }
    });
    walk::program_exprs(lir, &mut |e| {
        if inside(&e.ty, &is) {
            out.push(refused(e.span, what));
        }
    });
    once(out)
}

fn declared(lir: &Lir, what: &str, is: fn(&DTy) -> bool) -> Vec<Diag> {
    fn inside(t: &DTy, is: fn(&DTy) -> bool) -> bool {
        is(t) || t.inside().into_iter().any(|t| inside(t, is))
    }
    let mut out = Vec::new();
    declarations(lir, &mut |at, decl, _, d| {
        if d.is_some_and(|d| inside(d, is)) {
            out.push(refused(at, what).with_decl(decl));
        }
    });
    let mut stmt = |s: &Stmt| {
        if let StmtKind::Let { check: Some(d), .. } = &s.kind
            && inside(d, is)
        {
            out.push(refused(s.span, what));
        }
    };
    all_statements(lir, &mut stmt);
    once(out)
}

/// Takes a declaration, where it is and its whole name, and one type of it: of a value, or as declared, or both.
type Visit<'v> = &'v mut dyn FnMut(Span, &str, Option<&LTy>, Option<&DTy>);

/// Every type a declaration has. An operation of a library too, though nobody calls it: a printer writes them all.
fn declarations(lir: &Lir, f: Visit<'_>) {
    fn params(at: Span, decl: &str, ps: &[Param], f: Visit<'_>) {
        ps.iter().for_each(|p| f(at, decl, Some(&p.ty), Some(&p.check)));
    }
    for t in &lir.types {
        let fields: Vec<&Field> = match &t.def {
            TypeDef::Alias { of } => {
                f(t.info.span, &t.info.qualified, None, Some(of));
                Vec::new()
            }
            TypeDef::Record { fields } => fields.iter().collect(),
            TypeDef::Sum { variants } => variants.iter().flat_map(|v| &v.fields).collect(),
            TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
        };
        fields.into_iter().for_each(|x| f(t.info.span, &t.info.qualified, Some(&x.ty), Some(&x.check)));
    }
    lir.consts.iter().for_each(|c| f(c.info.span, &c.info.qualified, Some(&c.ty), c.declared.as_ref()));
    lir.states.iter().for_each(|s| f(s.info.span, &s.info.qualified, Some(&s.ty), Some(&s.check)));
    let fns = lir.fns.iter().map(|d| (&d.info, &d.params, &d.result, &d.result_check));
    let rules = lir.rules.iter().map(|d| (&d.info, &d.params, &d.result, &d.result_check));
    let tests = lir.tests.iter().map(|d| (&d.info, &d.params, &d.result, &d.result_check));
    for (info, ps, result, check) in fns.chain(rules).chain(tests) {
        params(info.span, &info.qualified, ps, f);
        f(info.span, &info.qualified, Some(result), check.as_ref());
    }
    lir.laws.iter().for_each(|l| params(l.info.span, &l.info.qualified, &l.params, f));
    for h in &lir.handlers {
        for o in &h.ops {
            let decl = format!("{}.{}.{}", h.library, h.name, o.name);
            o.params.iter().for_each(|ps| params(o.span, &decl, ps, f));
            f(o.span, &decl, Some(&o.result), None);
        }
    }
    for p in &lir.pretends {
        params(p.span, &p.name, &p.config, f);
        params(p.span, &p.name, &p.state, f);
    }
}

/// Where a node like this is, named as [`name`] names it.
fn nodes(lir: &Lir, is: fn(&ExprKind) -> bool) -> Vec<Diag> {
    let mut out = Vec::new();
    walk::program_exprs(lir, &mut |e| {
        if is(&e.kind) {
            out.push(refused(e.span, name(&e.kind)));
        }
    });
    once(out)
}

/// Where an expression like this is.
fn exprs(lir: &Lir, what: &str, is: impl Fn(&Expr) -> bool) -> Vec<Diag> {
    let mut out = Vec::new();
    walk::program_exprs(lir, &mut |e| out.extend(is(e).then(|| refused(e.span, what))));
    once(out)
}

fn prims(lir: &Lir, is: fn(Prim) -> bool) -> Vec<Diag> {
    let mut out = Vec::new();
    let mut push = |p: Prim, at: Span| {
        if is(p) {
            out.push(refused(at, &format!("the primitive `{}`", p.name())));
        }
    };
    walk::program_exprs(lir, &mut |e| match &e.kind {
        ExprKind::Prim { op, .. } => push(*op, e.span),
        ExprKind::Compare { links, .. } => links.iter().for_each(|(op, x)| push(*op, x.span)),
        _ => {}
    });
    all_statements(lir, &mut |s| {
        if let StmtKind::Mutate { op, .. } = &s.kind {
            push(*op, s.span);
        }
    });
    once(out)
}

/// One refusal per statement `what` names a form of.
fn statements(lir: &Lir, what: fn(&StmtKind) -> Option<&'static str>) -> Vec<Diag> {
    let mut out = Vec::new();
    all_statements(lir, &mut |s| out.extend(what(&s.kind).map(|w| refused(s.span, w))));
    out
}

fn patterns(lir: &Lir, what: &str, is: fn(&PatStep) -> bool) -> Vec<Diag> {
    let mut out = Vec::new();
    let mut pat = |p: &Pat, at: Span| {
        if p.steps.iter().any(is) {
            out.push(refused(at, what));
        }
    };
    walk::program_exprs(lir, &mut |e| match &e.kind {
        ExprKind::Is { pat: p, .. } => pat(p, e.span),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| pat(&a.pat, a.value.span)),
        _ => {}
    });
    all_statements(lir, &mut |s| {
        if let StmtKind::Match { arms, .. } = &s.kind {
            arms.iter().for_each(|a| pat(&a.pat, a.body.span));
        }
    });
    once(out)
}

/// Every statement of a program.
fn all_statements(lir: &Lir, f: &mut dyn FnMut(&Stmt)) {
    walk::program_exprs(lir, &mut |e| walk::block_stmts(e, f));
    lir.tests.iter().for_each(|t| walk::own_stmts(&t.body.stmts, f));
}

/// Each place once.
fn once(mut found: Vec<Diag>) -> Vec<Diag> {
    let mut seen = Vec::new();
    found.retain(|d| {
        let new = !seen.contains(&d.span);
        seen.push(d.span);
        new
    });
    found
}
