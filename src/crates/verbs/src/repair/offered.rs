//! The law that a red one lacks. Where a law breaks from a drawn start, its diagnostic guesses at one more law that rules
//! that start out; here that is tried, as every fix is, and what the next start lacks is tried with it.

use super::search::{Mended, held_against};
use super::spent::Spent;
use crate::test::{ALLOWED, Trial, is_red};
use spec_lang_diag::contract::{Effect, Fix};
use spec_lang_diag::{Alternative, Diag};
use spec_lang_ir::Program;
use spec_lang_testing::{Check, Config, checks};
use std::collections::BTreeSet;

/// So many laws at the most are put beside a red one: each rules out the start where the one before left it red.
const LAWS: usize = 5;

/// What came of a guess.
pub(super) enum Tried {
    Mends(Mended),
    /// Why it does not.
    Not(String),
    /// Nobody knows: the steps for it ran out.
    Open,
}

/// Try the law that `guess` puts behind the red check `name`. `None` where that is no law.
pub(super) fn missing_law(
    trial: &Trial<'_>,
    name: &str,
    guess: &Alternative,
    red_before: &BTreeSet<&str>,
) -> Option<(Tried, Spent)> {
    let p = &trial.base.program.prog;
    let mut edit = guess.edits.first()?.clone();
    let mut spent = Spent::default();
    let short = name.rsplit('.').next().unwrap_or(name);
    let known: BTreeSet<String> = named(p).into_iter().map(|(_, name)| name).collect();
    let mut came = Tried::Open;
    for _ in 0..LAWS {
        spent.add(&Spent::load());
        let Some(there) = trial.with(&edit) else {
            return Some((Tried::Not("tried: one more law, and with it the program does not check".into()), spent));
        };
        let there_is = &there.program.prog;
        let mut runs = trial.runs(&there, Config { verdict_only: false, ..trial.config }, ALLOWED);
        // The new laws first: one that is false mends nothing.
        let (new, old): (Vec<_>, Vec<_>) = named(there_is).into_iter().partition(|(_, is)| !known.contains(is));
        let asked = new.iter().chain(old.iter().filter(|(_, is)| is == name));
        let red = asked.map(|(check, is)| (is, runs.check(*check))).find(|(_, result)| is_red(result));
        spent.add(&Spent::of(&runs));
        let laws = more_laws(new.len());
        let Some((is, result)) = red else {
            let (held, more) = held_against(trial, &there, red_before);
            spent.add(&more);
            let tried = match held {
                Some((checked, mends)) => {
                    let does = format!("with {laws} `{short}` is green as it stands{}; tried", too(name, &mends));
                    let fix = Fix { does, edits: vec![edit], effect: Effect::Strengthens, checked };
                    Tried::Mends(Mended { fix, mends })
                }
                None if more.undecided => Tried::Open,
                None => {
                    let which = in_short(new.iter().map(|(_, is)| is));
                    Tried::Not(format!("tried: with {laws}, {which}, `{short}` holds and another check fails"))
                }
            };
            return Some((tried, spent));
        };
        if runs.ran_out() {
            return Some((Tried::Open, spent));
        }
        came = Tried::Not(if is == name {
            let which = in_short(new.iter().map(|(_, is)| is));
            format!(
                "tried: with {laws}, {which}, `{short}` still fails: from another start, or for a reason of its own"
            )
        } else {
            format!("tried: one more law, {}, fails itself, from a start of its own", in_short([is].into_iter()))
        });
        // What that start lacks stands behind the red law too, whose end is where it was.
        match result.diag.as_ref().and_then(Diag::guess).and_then(|next| next.edits.first()) {
            Some(next) => edit.text.insert_str(0, &next.text),
            None => break,
        }
    }
    Some((came, spent))
}

/// "`books_stay`, `loans_is_in_books`"
fn in_short<'n>(names: impl Iterator<Item = &'n String>) -> String {
    let short = names.map(|name| format!("`{}`", name.rsplit('.').next().unwrap_or(name)));
    short.collect::<Vec<_>>().join(", ")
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
