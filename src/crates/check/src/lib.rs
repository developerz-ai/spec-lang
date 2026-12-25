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
//!   never has, names a body binds and nobody reads, two arguments of one type without names.
//!
//! Name, note, guard-form, arity and state-ownership errors come from the IR
//! loader itself; this crate adds what needs the whole program.

mod access;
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
mod lint;
mod memo;
mod neighbours;
mod note_args;
mod own;
mod places;
mod repeat;
mod settled;
mod texts;
mod unread;
mod vacuous;
mod waits;

pub use defaults::valued;
use dropped::Acts;
use spec_lang_diag::Diag;
use spec_lang_ir::{Expr, ExprKind, Program};
use spec_lang_types::{Checked, Labels, Typed, infer_and_settle, settle_owned};
use spec_lang_world::stack::with_stack;

/// The check stage: every error, those of one step in declaration order. A program whose types or effects are wrong
/// is not evaluated: its constants may lean on a world.
pub fn check(mut prog: Program) -> Result<Checked, Box<CheckFailure>> {
    let types = infer_and_settle(&mut prog);
    check_values(check_forms(prog, types)?)
}

/// The first part of [`check`], for whoever has what [`infer_and_settle`] says of the program already: all that no value
/// decides. What passes is no [`Checked`] to run before [`check_values`] has seen it.
pub fn check_forms(mut prog: Program, types: (Typed, Vec<Diag>)) -> Result<Checked, Box<CheckFailure>> {
    let (mut typed, mut errors) = types;
    let is_typed = errors.is_empty();
    let (fns, rules) = effects::infer(&prog);
    errors.extend(effects::check_uses(&prog, &fns, &rules));
    errors.extend(memo::check_memos(&prog, &fns));
    errors.extend(access::check_access(&prog, &fns));
    errors.extend(flows::check_flows(&prog, &fns));
    errors.extend(entries::check_entries(&prog, &rules));
    errors.extend(places::check_places(&prog, &typed, &rules));
    let (unowned, owned) = own::check_owned(&prog);
    if is_typed {
        errors.extend(unowned);
        settle_owned(&mut prog, &mut typed, owned);
        errors.extend(budget::check_budgets(&prog, &typed, &rules));
    }
    errors.extend(closed::check_closed(&prog, &fns));
    errors.extend(repeat::check_repeat(&prog, &typed, &rules));
    let fails = fails::Fails::of(&prog, &typed);
    errors.extend(fails.undeclared());
    errors.extend(fails.pretended());
    errors.extend(either::check_either(&prog, &typed, &fails));
    let acts = Acts { p: &prog, typed: &typed, fns: &fns, rules: &rules, fails: &fails };
    errors.extend(devices::check_devices(&acts));
    errors.extend(dropped::check_dropped(&acts, &errors));
    errors.extend(vacuous::check_vacuous(&acts));
    errors.extend(texts::check_texts(&prog));
    let mut labels = Labels::default();
    if errors.is_empty() {
        (labels, errors) = with_stack(|| spec_lang_types::labels(&prog, &typed));
        errors.extend(with_stack(|| spec_lang_types::tenants(&prog, &typed)));
    }
    passed(Checked::new(prog, typed, labels), errors)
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
    each_once(&mut out);
    out
}

/// Whether `e` names a local: a parameter, or one it binds itself.
fn mentions_local(p: &Program, e: &Expr) -> bool {
    let mut found = false;
    spec_lang_ir::visit::walk_expr(p, e, &mut |x| found |= matches!(x.kind, ExprKind::Local(_)));
    found
}
