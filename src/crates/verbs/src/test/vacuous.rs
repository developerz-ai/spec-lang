//! `E-VACUOUS`: a check that passed, or a part of one, and asked nothing.

use super::given::{Came, Thin, starts};
use crate::{Loaded, Project};
use spec_lang_cache::{Store, Tested};
use spec_lang_diag::Diag;
use spec_lang_ir::{BinOp, CmpOp, DeclRef, Expr, ExprKind, LawDecl, Program, RuleDecl, RuleId};
use spec_lang_syntax::Span;
use spec_lang_testing::{Calls, Check, CheckResult, Config, Evidence, Status, Stops, Waits, checks};
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// What the checks of `tested` waited for in vain: rules a law traces that refused every call, and the premises no run
/// met. What hangs on them was never asked. `stops` says when nobody waits any more for a test that the law could start
/// from, `None` that nobody does at all.
pub fn vacuous(
    project: &Project,
    loaded: &Loaded<Checked>,
    tested: &Tested,
    config: Config,
    store: &Store,
    stops: Option<Stops<'_>>,
) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    let passed = tested.report.checks.iter().filter(|c| c.status == Status::Pass);
    let asked: Vec<(&CheckResult, Check, Option<Thin>)> =
        passed.filter_map(|r| all.get(&r.name).map(|c| (r, *c, thin(*c, r)))).collect();
    let laws: Vec<Thin> = asked.iter().filter_map(|(.., t)| t.clone()).collect();
    let came = stops.map(|stops| starts(project, loaded, config, store, &laws, stops)).unwrap_or_default();
    let mut came = came.into_iter();
    let mut found = Vec::new();
    for (result, check, thin) in &asked {
        if let (Some(thin), Evidence::Traces(traces)) = (thin, &result.evidence) {
            let (law, came) = (p.law(thin.law), came.next().flatten());
            let named = law.trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
            for (nth, i) in thin.dead.iter().enumerate() {
                let Some((r, calls)) = named.get(*i).zip(traces.calls.get(*i)) else { continue };
                found.push(instead(p, law, *r, nth, came.as_ref(), refused(p, law, *r, calls, result)));
            }
        }
        found.extend(result.unmet_of(p, *check).into_iter().map(|q| unmet(q.waits, q.at, result)));
    }
    found
}

/// The rules that a law that passed traces and that refused every call.
pub(super) fn thin(check: Check, result: &CheckResult) -> Option<Thin> {
    let (Check::Law(law), Evidence::Traces(traces)) = (check, &result.evidence) else { return None };
    let dead: Vec<usize> = (0..traces.calls.len()).filter(|i| traces.calls[*i].all_refused()).collect();
    (!dead.is_empty()).then_some(Thin { law, dead })
}

/// What to do about the `nth` of the rules that refused every call of the law: to start it where they do not.
fn instead(p: &Program, law: &LawDecl, r: RuleId, nth: usize, came: Option<&Came>, d: Diag) -> Diag {
    let (rule, module) = (p.rule(r), law.info.module);
    let name = &rule.info.name;
    let begins = match law.given.is_empty() {
        true => "its traces start as the program begins, after some calls, or in a drawn world",
        false => "all its traces start in the world of its `@given`",
    };
    if let Some(Came::Start(start)) = came
        && let Some((accepted, all)) = start.of(nth)
    {
        let test = start.test();
        let came = if start.is_false {
            format!("`{name}` is let in there ({accepted} of {all} calls), and the law is false")
        } else {
            format!("`{name}` is let in there ({accepted} of {all} calls); no trace starts elsewhere then")
        };
        return d
            .with_note(format!("{begins}, and none of these lets `{name}` in"))
            .with_alternative(format!("start it where the test `{test}` ends: {came}"), vec![start.edit(law)]);
    }
    if let Some(param) = rule.clauses().find_map(|(_, g)| has_to_equal(rule, &g.cond)) {
        return d.with_note(format!(
            "values are drawn, and `{param}` has to equal one: trace a rule that looks the right one up and calls `{name}`"
        ));
    }
    let nor = match came {
        Some(Came::None { tried: 1.. }) => ", nor does the end of any test here",
        _ => "",
    };
    let named = p.name_in(module, DeclRef::Rule(r)).unwrap_or_else(|| name.clone());
    d.with_note(format!("{begins}, and none of these lets `{name}` in{nor}")).with_note(format!(
        "write a test that ends in a world where `{named}(..)` is let in, and start the law there, `@given(<that test>)`; or \
         trace the rules that lead to one; or, if there is no such world, mend the guard"
    ))
}

fn refused(p: &Program, law: &LawDecl, r: RuleId, calls: &Calls, result: &CheckResult) -> Diag {
    let rule = p.rule(r);
    let name = &rule.info.name;
    let all: u32 = calls.refused.iter().sum();
    let at = law.trace().map_or(law.info.name_span, |(i, _)| law.params[i].span);
    let message = format!("no call of `{name}` was accepted: all {all} were refused in {}", result.evidence);
    let mut d = Diag::warning("E-VACUOUS", at, message).with_decl(&result.decl);
    for (i, n) in calls.refused.iter().enumerate().filter(|(_, n)| **n > 0) {
        d = d.with_note(match rule.clauses().nth(i) {
            Some((_, g)) => format!("{n} by `{}` else {}", p.snippet(g.cond.span), g.error.error.name),
            None => format!("{n} by what the rule does after its guards"),
        });
    }
    let rest = if result.vacuous {
        "the law was asked about refusals alone".to_string()
    } else {
        format!("the law was never asked what holds after `{name}` did something")
    };
    d.with_note(rest)
}

/// The parameter that a clause lets in with one value alone, as in `@guard(amount == price)`.
fn has_to_equal<'p>(rule: &'p RuleDecl, cond: &Expr) -> Option<&'p str> {
    match &cond.kind {
        ExprKind::Binary(BinOp::And, a, b) => has_to_equal(rule, a).or_else(|| has_to_equal(rule, b)),
        ExprKind::Compare(first, rest) if matches!(rest[..], [(CmpOp::Eq, _)]) => {
            let sides = std::iter::once(&**first).chain(rest.iter().map(|(_, e)| e));
            let mut named = sides.filter_map(|e| if let ExprKind::Local(name) = &e.kind { Some(*name) } else { None });
            let name = named.next()?;
            rule.params.iter().find(|p| p.name == name).map(|p| p.name.as_str())
        }
        _ => None,
    }
}

fn unmet(waits: Waits, at: Span, result: &CheckResult) -> Diag {
    let (message, behind, mend) = match waits {
        Waits::Implies => (
            "nothing met this premise",
            "what stands right of `implies` was never asked, so the check holds whatever it says",
            "draw what meets it, narrow the parameter's type to it, or give an example that does",
        ),
        Waits::Reached => (
            "no run came here",
            "it was never asked, so the test holds whatever it says",
            "draw what leads here, or give an example that does",
        ),
    };
    Diag::warning("E-VACUOUS", at, format!("{message} in {}", result.evidence))
        .with_decl(&result.decl)
        .with_note(behind)
        .with_note(mend)
}
