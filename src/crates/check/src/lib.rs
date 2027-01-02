//! Stages 2 and 3 of `spec-lang test`, after name resolution in the IR:
//!
//! * [`check`] (errors): every expression has a type; every `pub` rule writes `@uses`, and what it lists
//!   covers the effects its body has, called rules and fns included; every `pub` declaration lists in `@fails` what it
//!   can fail with beside its guards and `Missing`; a place that a call changes is lent to it, and to it alone; an owned
//!   value ends once; what is computed outside a world reads none; whoever may be called from outside says by whom;
//!   every move that is written out has an edge; every default, constant, state initial value and argument of a note is
//!   of its declared type; what `@retry` does again is safe to do again; every statement does something, and every
//!   condition decides something. What passes is a [`Checked`], the only program that runs or is lowered.
//! * [`lint`] (warnings): `pub` rules without `@why`, unused `use` items and
//!   private declarations, tests that expect nothing, laws whose trace names
//!   a rule that cannot change what the law reads, declared effects the body
//!   never has, names a body binds and nobody reads, two arguments of one type without names, rows that a rule gives
//!   to whoever calls.
//!
//! Name, note, guard-form, arity and state-ownership errors come from the IR
//! loader itself; this crate adds what needs the whole program.

mod access;
mod beside;
mod budget;
mod clock;
mod closed;
mod defaults;
mod devices;
mod dropped;
pub mod effects;
mod either;
mod entries;
mod fails;
mod flows;
mod idle;
mod lint;
mod memo;
mod neighbours;
mod note_args;
mod own;
mod places;
mod repeat;
mod rows;
mod settled;
mod slips;
mod starts;
mod stores;
mod texts;
mod unread;
mod vacuous;
mod waits;

use beside::Leaning;
pub use defaults::valued;
use dropped::Acts;
pub use repeat::steps_of_tasks;
use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, ExprKind, Program, Rest};
use spec_lang_types::{Checked, Typed, infer_and_settle, settle_owned};
use spec_lang_world::stack::with_stack;

/// The check stage: every error, those of one step in declaration order. A program whose types or effects are wrong
/// is not evaluated: its constants may lean on a world.
pub fn check(mut prog: Program) -> Result<Checked, Box<CheckFailure>> {
    let types = infer_and_settle(&mut prog);
    check_values(check_forms(prog, types)?)
}

/// The first part of [`check`], for whoever has what [`infer_and_settle`] says of the program already: all that no value
/// decides. What passes is no [`Checked`] to run before [`check_values`] has seen it.
pub fn check_forms(prog: Program, types: (Typed, Vec<Diag>)) -> Result<Checked, Box<CheckFailure>> {
    let (program, mut errors) = forms(prog, types, &[]);
    if !errors.is_empty() {
        // Else [`check_values`] is asked.
        errors.extend(values_beside(&program, &errors));
    }
    passed(program, errors)
}

/// What else is wrong with a program that does not load ([`Rest`]). `types` is what [`infer_and_settle`] says of it.
pub fn check_rest(rest: Rest, types: (Typed, Vec<Diag>)) -> Vec<Diag> {
    let Rest { prog, unread, told } = rest;
    let (typed, mut of_types) = types;
    let leans = Leaning::on(&prog, &told);
    of_types.retain(|d| !leans.brings(&prog, d) && beside::decl_of(&prog, d).is_none_or(|of| !unread.contains(&of)));
    let (from, (program, mut found)) = (of_types.len(), forms(prog, (typed, of_types), &told));
    found.extend(values_beside(&program, &found));
    let prog = program.prog;
    let beside = leans.apart(&prog, found.split_off(from));
    found.extend(beside);
    // What is wrong at one place is told once.
    let at = |d: &Diag| told.iter().filter_map(|x| x.span).any(|x| d.span.is_some_and(|at| at.meets(x)));
    found.retain(|d| !at(d));
    each_once(&mut found);
    found.iter_mut().for_each(|e| prog.blame(e));
    found
}

/// Every error that no value decides, behind those of the types. `told` is what is wrong already.
fn forms(mut prog: Program, types: (Typed, Vec<Diag>), told: &[Diag]) -> (Checked, Vec<Diag>) {
    let (mut typed, mut errors) = types;
    let is_typed = errors.is_empty();
    let ill_typed = Leaning::on(&prog, &errors);
    let (fns, rules) = effects::infer(&prog);
    errors.extend(effects::check_uses(&prog, &fns, &rules));
    errors.extend(memo::check_memos(&prog, &fns));
    errors.extend(access::check_access(&prog, &fns));
    errors.extend(flows::check_flows(&prog, &fns));
    errors.extend(entries::check_entries(&prog, &rules));
    errors.extend(places::check_places(&prog, &typed, &rules));
    let (unowned, owned) = own::check_owned(&prog);
    errors.extend(ill_typed.apart(&prog, unowned));
    if is_typed {
        settle_owned(&mut prog, &mut typed, owned);
    }
    errors.extend(ill_typed.apart(&prog, budget::check_budgets(&prog, &typed, &rules)));
    errors.extend(closed::check_closed(&prog, &fns));
    errors.extend(starts::check_starts(&prog));
    let fails = fails::Fails::of(&prog, &typed);
    errors.extend(repeat::check_repeat(&prog, &typed, (&fns, &rules), &fails));
    errors.extend(fails.undeclared());
    errors.extend(fails.pretended());
    errors.extend(either::check_either(&prog, &typed, &fails));
    let acts = Acts { p: &prog, typed: &typed, fns: &fns, rules: &rules, fails: &fails };
    errors.extend(devices::check_devices(&acts));
    errors.extend(dropped::check_dropped(&acts, &errors));
    errors.extend(vacuous::check_vacuous(&acts));
    errors.extend(ill_typed.apart(&prog, idle::check_idle(&acts)));
    errors.extend(texts::check_texts(&prog));
    let wrong = Leaning::on(&prog, &errors);
    let (labels, flows) = with_stack(|| spec_lang_types::labels(&prog, &typed));
    errors.extend(wrong.apart(&prog, flows));
    let tenants = with_stack(|| spec_lang_types::tenants(&prog, &typed));
    let all: Vec<Diag> = told.iter().chain(&errors).cloned().collect();
    errors.extend(Leaning::on(&prog, &all).with_what_they_write(&prog).apart(&prog, tenants));
    (Checked::new(prog, typed, labels), errors)
}

/// What [`check_values`] says of what does not lean on one of `errors`.
fn values_beside(program: &Checked, errors: &[Diag]) -> Vec<Diag> {
    let mut values = with_stack(|| defaults::check_defaults(program));
    // One without a name says that there is no first world, and what is wrong already may be why.
    values.retain(|d| d.decl.is_some());
    Leaning::on(&program.prog, errors).apart(&program.prog, values)
}

/// The second part: the initial world, the constants, the defaults and the arguments of notes, each evaluated. What it
/// says hangs on [`valued`] alone, and on what that leans on.
pub fn check_values(program: Checked) -> Result<Checked, Box<CheckFailure>> {
    let errors = with_stack(|| defaults::check_defaults(&program));
    passed(program, errors)
}

fn passed(program: Checked, mut errors: Vec<Diag>) -> Result<Checked, Box<CheckFailure>> {
    if errors.is_empty() {
        return Ok(program);
    }
    each_once(&mut errors);
    errors.iter_mut().for_each(|e| program.prog.blame(e));
    Err(Box::new(CheckFailure { prog: program.prog, errors }))
}

/// The value of an arm with `|` is looked at once for each side, and says the same every time.
fn each_once(said: &mut Vec<Diag>) {
    let mut told: Vec<Diag> = Vec::new();
    said.retain(|d| {
        let new = !told.contains(d);
        told.extend(new.then(|| d.clone()));
        new
    });
}

/// A program with errors. It is still there to be shown.
#[derive(Debug)]
pub struct CheckFailure {
    pub prog: Program,
    pub errors: Vec<Diag>,
}

/// Warnings of the lint stage, in declaration order.
pub fn lint(prog: &Program, typed: &Typed) -> Vec<Diag> {
    let mut out = lint::lint(prog);
    settled::settled(prog, typed, &mut out);
    slips::slips(prog, typed, &mut out);
    stores::stores(prog, &mut out);
    out.extend(with_stack(|| rows::rows(prog, typed)));
    each_once(&mut out);
    out
}

/// Whether `e` names a local: a parameter, or one it binds itself.
fn mentions_local(p: &Program, e: &Expr) -> bool {
    let mut found = false;
    spec_lang_ir::visit::walk_expr(p, e, &mut |x| found |= matches!(x.kind, ExprKind::Local(_)));
    found
}
