//! The edges of a `fn` or a rule: of each choice it makes the last call on one side and the first on the other, and the
//! rows of a table that pins them.
//!
//! An edge is found and not computed: a call on one side of a choice is moved by one of its numbers until it is on the
//! other, and halved from there. So it holds for whatever decides the choice, a `fn` it calls included.

mod ints;
mod look;
mod points;
mod table;
mod tell;

use crate::test::declarations;
use crate::{Loaded, gave};
use look::{Look, Shown, Sides};
pub use points::Kind;
use points::{Point, points};
use spec_lang_engine::Value;
use spec_lang_engine::display::{show, show_state};
use spec_lang_ir::*;
use spec_lang_testing::Config;
use spec_lang_types::{Checked, Type};

/// What was found of one declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edges {
    pub decl: String,
    pub kind: &'static str,
    pub at: String,
    pub choices: Vec<Choice>,
    /// The table to paste: rows of its own `@cases` for a `fn`, a test for a rule.
    pub table: Vec<String>,
    /// The rows of its own `@cases` in that, one by one: for a `fn` that has some they go behind those.
    pub rows: Vec<String>,
    /// The use of a kind that stands for it, `counter seats`: its text is the kind's, so no table goes beside it.
    pub part_of: Option<String>,
    /// What it does hangs on numbers or identities that it draws. A test draws others, so no row can say what comes.
    pub drawn: bool,
    /// The states of other modules without which some of the calls are not made: no test beside it can give them.
    pub out_of_reach: Vec<String>,
    /// How many of the calls have a value that no row can say, a `@pii` or a `@secret` one or a function: they are not in the
    /// table either.
    pub hidden: usize,
    /// The calls it began from, and what they were drawn with.
    pub runs: u32,
    pub seed: u64,
}

/// One choice, or one part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub kind: Kind,
    /// What is asked, as it is written.
    pub asks: String,
    pub at: String,
    pub holds: Option<Call>,
    pub fails: Option<Call>,
    /// The two differ by one step in one number, a cent of an amount in cents: nothing is between them.
    pub is_edge: bool,
}

/// A call in a world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub asks: String,
    pub gives: String,
    /// The time when it is made, where that is not the beginning: `20min`.
    pub now: Option<String>,
    /// The states that are not as they are at the beginning.
    pub world: Vec<(String, String)>,
}

/// The edges of the one declaration that `name` means.
pub fn of(loaded: &Loaded<Checked>, name: &str, config: Config) -> Result<Edges, String> {
    match declarations(loaded, &[name])?[..] {
        [d] => edges(loaded, d, config),
        _ => Err(format!("`{name}` is more than one declaration: name a fn or a rule")),
    }
}

/// The edges of `d`; why there are none to look for, where nobody can call it or nothing runs it.
pub fn edges(loaded: &Loaded<Checked>, d: DeclRef, config: Config) -> Result<Edges, String> {
    let program = &loaded.program;
    let p = &program.prog;
    let (params, generics, body) = match d {
        DeclRef::Fn(f) => (&p.func(f).params, &p.func(f).generics, &p.func(f).body),
        DeclRef::Rule(r) => (&p.rule(r).params, &p.rule(r).generics, &p.rule(r).body),
        _ => return Err(format!("`{}` is a {}: edges are of a fn or a rule", p.info(d).name, p.kind_of(d))),
    };
    let name = &p.info(d).name;
    if !generics.is_empty() {
        return Err(format!("`{name}` has type parameters: nobody says of which types"));
    }
    if body.foreign().is_some() {
        return Err(format!("the body of `{name}` is `foreign`: only a backend runs it"));
    }
    if let Some(lent) = params.iter().find(|x| x.mode == Mode::Mut) {
        return Err(format!("`{name}` changes the place `{}` that it is lent: a row has none to lend", lent.name));
    }
    let result = if let DeclRef::Fn(f) = d { p.func(f).result.as_ref() } else { None };
    if result.is_some_and(Ty::holds_function) || program.typed.results.get(&d).is_some_and(Type::holds_function) {
        return Err(format!("`{name}` gives a function: no row can say which"));
    }
    let gives = matches!(d, DeclRef::Rule(r) if p.rule(r).result_own);
    if gives || params.iter().any(|x| x.mode == Mode::Own) {
        return Err(format!("`{name}` hands on what somebody owns: a row owns nothing"));
    }
    let points = points(p, d);
    let look = Look::of(program, d, params, config).map_err(|d| d.message)?;
    let (sides, runs) = look.sides(program, &points, config);
    let shown = told(&points, &sides);
    let reply = gave::labels(program, d);
    let call = |s: &Shown| Call {
        asks: table::call(p, d, &s.case.args),
        gives: s.gave.text(p, reply),
        now: s.case.now.as_ref().filter(|now| **now != Value::Time(0)).map(|now| show(p, now)),
        world: look.world(&s.case).into_iter().map(|(s, v)| (table::state(p, d, s), show_state(p, s, v))).collect(),
    };
    let choice = |i: &usize| {
        let (point, sides) = (&points[*i], &sides[*i]);
        Choice {
            kind: point.kind,
            asks: p.snippet(point.span).split_whitespace().collect::<Vec<_>>().join(" "),
            at: p.location(point.span).to_string(),
            holds: sides.holds.as_ref().map(call),
            fails: sides.fails.as_ref().map(call),
            is_edge: sides.at.is_some(),
        }
    };
    let part_of = p.part_of(d);
    let drawn = matches!(d, DeclRef::Rule(r) if p.is_drawn(r));
    let rows = if part_of.is_some() || drawn { Vec::new() } else { rows_of(&shown, &sides) };
    let table = table::of(p, d, params, reply, &rows, &|case| look.world(case));
    Ok(Edges {
        decl: p.qualified(p.info(d)),
        kind: p.kind_of(d),
        at: p.location(p.info(d).span).to_string(),
        choices: shown.iter().map(choice).collect(),
        table: table.texts,
        rows: table.rows,
        part_of,
        drawn,
        out_of_reach: table.out_of_reach,
        hidden: table.hidden,
        runs,
        seed: config.seed,
    })
}

/// Every call to pin, in the order of the choices.
fn rows_of<'a>(shown: &[usize], sides: &'a [Sides]) -> Vec<&'a Shown> {
    shown.iter().flat_map(|i| [&sides[*i].holds, &sides[*i].fails]).flatten().collect()
}

/// The points to tell: of a choice made of several parts each of those, else the choice itself. A part that no run asked
/// says so. A comparison that no choice asks and that came out both ways in every run, as in a loop, has no sides.
fn told(points: &[Point], sides: &[Sides]) -> Vec<usize> {
    let has_parts = |i: usize| points.iter().any(|x| x.within == Some(i));
    let has_sides = |i: usize| sides[i].holds.is_some() || sides[i].fails.is_some();
    let is_told = |i: &usize| match points[*i] {
        Point { within: Some(_), .. } => true,
        Point { kind: Kind::Compare, .. } => has_sides(*i),
        _ => !has_parts(*i),
    };
    (0..points.len()).filter(is_told).collect()
}
