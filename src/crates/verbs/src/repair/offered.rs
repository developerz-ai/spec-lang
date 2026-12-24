//! The law that a red one lacks. Where a law breaks from a drawn start, its diagnostic offers one more law that rules that
//! start out; here that is tried, as every fix is, and what the next start lacks is offered with it.

use super::search::{Mended, held_against};
use super::spent::Spent;
use crate::test::{ALLOWED, Trial, is_red};
use spec_lang_diag::contract::{Effect, Fix};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::Program;
use spec_lang_syntax::Span;
use spec_lang_testing::{Check, Config, checks};
use std::collections::BTreeSet;

/// So many laws at the most are put beside a red one: each rules out the start where the one before left it red.
const LAWS: usize = 5;

/// What came of an offer.
pub(super) enum Tried {
    Mends(Mended),
    /// It is so of the program, and the red law wants more than that.
    TooLittle(String),
    /// It is none after all, and why.
    Not(String),
}

/// The edit that `d` offers to rule out the start it breaks from: it stands behind the law, which ends at `end`.
fn offer(d: &Diag, end: Span) -> Option<&Edit> {
    d.alternatives.first()?.edits.first().filter(|e| e.span == end)
}

/// Try the law that the diagnostic `d` of the red check `name` offers. `None` where it offers none.
pub(super) fn missing_law(
    trial: &Trial<'_>,
    name: &str,
    d: &Diag,
    red_before: &BTreeSet<&str>,
) -> Option<(Tried, Spent)> {
    let p = &trial.base.program.prog;
    let (law, _) = named(p).into_iter().find(|(_, is)| is == name)?;
    let of = p.info(law.decl()).span;
    let end = Span::new(of.file, of.hi, of.hi);
    let mut edit = offer(d, end)?.clone();
    let mut spent = Spent::default();
    let short = name.rsplit('.').next().unwrap_or(name);
    let known: BTreeSet<String> = named(p).into_iter().map(|(_, name)| name).collect();
    let mut came = Tried::TooLittle(String::new());
    for _ in 0..LAWS {
        spent.add(&Spent::load());
        let Some(there) = trial.with(&edit) else {
            return Some((Tried::Not("tried: the program does not check with the law that is offered".into()), spent));
        };
        let there_is = &there.program.prog;
        let mut runs = trial.runs(&there, Config { verdict_only: false, ..trial.config }, ALLOWED);
        // The new laws first: one that is false mends nothing.
        let (new, old): (Vec<_>, Vec<_>) = named(there_is).into_iter().partition(|(_, is)| !known.contains(is));
        let asked = new.iter().chain(old.iter().filter(|(_, is)| is == name));
        let red = asked.map(|(check, is)| (check, is, runs.check(*check))).find(|(.., result)| is_red(result));
        spent.add(&Spent::of(&runs));
        let Some((check, is, result)) = red else {
            let (held, more) = held_against(trial, &there, red_before);
            spent.add(&more);
            let tried = match held {
                Some((checked, mends)) => {
                    let does = format!(
                        "with {} `{short}` is green as it stands{}; tried",
                        more_laws(new.len()),
                        too(name, &mends)
                    );
                    let fix = Fix { does, edits: vec![edit], effect: Effect::Strengthens, checked };
                    Tried::Mends(Mended { fix, mends })
                }
                None => {
                    Tried::Not(format!("tried: with the law that is offered `{short}` holds, and another check fails"))
                }
            };
            return Some((tried, spent));
        };
        came = if is == name {
            Tried::TooLittle(format!(
                "tried: the law that is offered holds, and with it `{short}` still fails: from another start, or for a \
                 reason of its own"
            ))
        } else {
            Tried::Not(format!("tried: `{is}`, which is offered, fails itself, from a start of its own"))
        };
        // What that start lacks stands behind the red law too, whose end is where it was.
        let of = there_is.info(check.decl()).span;
        match result.diag.as_ref().and_then(|d| offer(d, Span::new(of.file, of.hi, of.hi))) {
            Some(next) => edit.text.insert_str(0, &next.text),
            None => break,
        }
    }
    Some((came, spent))
}

fn more_laws(n: usize) -> String {
    if n == 1 { "one more law".to_string() } else { format!("{n} more laws") }
}

/// The other checks that are green with it.
fn too(name: &str, mends: &[String]) -> String {
    let too: Vec<&str> = mends.iter().filter(|other| *other != name).map(String::as_str).collect();
    match &too[..] {
        [] => String::new(),
        [one] => format!(", and so is {one}"),
        more => format!(", and so are {}", more.join(", ")),
    }
}

fn named(p: &Program) -> Vec<(Check, String)> {
    checks(p).into_iter().map(|c| (c, c.name(p))).collect()
}
