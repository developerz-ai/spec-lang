//! `E-VACUOUS`: a check that passed, or a part of one, and asked nothing.

use crate::Loaded;
use spec_lang_cache::Tested;
use spec_lang_diag::Diag;
use spec_lang_ir::{BinOp, CmpOp, Expr, ExprKind, LawDecl, Program, RuleDecl, RuleId};
use spec_lang_syntax::Span;
use spec_lang_testing::{Calls, Check, CheckResult, Evidence, Status, Waits, checks};
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// What the checks of `tested` waited for in vain: rules a law traces that refused every call, and the premises no run
/// met. What hangs on them was never asked.
pub fn vacuous(loaded: &Loaded<Checked>, tested: &Tested) -> Vec<Diag> {
    let p = &loaded.program.prog;
    let all: BTreeMap<String, Check> = checks(p).into_iter().map(|c| (c.name(p), c)).collect();
    let mut found = Vec::new();
    for result in tested.report.checks.iter().filter(|c| c.status == Status::Pass) {
        let Some(check) = all.get(&result.name) else { continue };
        if let (Check::Law(l), Evidence::Traces(traces)) = (check, &result.evidence) {
            let law = p.law(*l);
            let named = law.trace().map(|(_, set)| &set.rules[..]).unwrap_or_default();
            let dead = named.iter().zip(&traces.calls).filter(|(_, c)| c.all_refused());
            found.extend(dead.map(|(r, c)| refused(p, law, *r, c, result)));
        }
        found.extend(result.unmet_of(p, *check).into_iter().map(|q| unmet(q.waits, q.at, result)));
    }
    found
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
    let named = rule.clauses().find_map(|(_, g)| has_to_equal(rule, &g.cond));
    d.with_note(rest).with_note(match named {
        Some(param) => format!(
            "values are drawn, and `{param}` has to equal one: trace a rule that looks the right one up and calls `{name}`"
        ),
        None => "mend the guard, or trace the rules that make a world it lets in".to_string(),
    })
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
