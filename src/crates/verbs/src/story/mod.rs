//! A check as a story: given, when, then, in plain words made of the names and the reasons in the program. For the
//! person who says yes and does not read code.
//!
//! Nothing is made up: a word is a name of the program, a `@why` is quoted, and what has no plain words is shown as it is
//! written. A scenario is told from its text, a law or a property that broke from the run that broke it.

mod english;
mod run;
mod scene;
mod tell;

use crate::Loaded;
use crate::test::named;
use english::{English, Moment};
pub(crate) use english::{listed, one_of, words};
use scene::Scene;
use spec_lang_ir::*;
use spec_lang_testing::{Check, Config, Counterexample, Evidence, Judged, Runner, Status, Table, retold};
use spec_lang_types::Checked;
use spec_lang_view::facts::Facts;
use spec_lang_view::sequence::test_sequence;
pub use tell::reply;

/// How a line goes on from the one before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Given,
    Where,
    When,
    Then,
    /// The lines below it, for each of these.
    Each,
    If,
}

impl Word {
    pub fn as_str(self) -> &'static str {
        match self {
            Word::Given => "given",
            Word::Where => "where",
            Word::When => "when",
            Word::Then => "then",
            Word::Each => "for each",
            Word::If => "if",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// How many lines it is inside of.
    pub depth: usize,
    pub word: Word,
    pub text: String,
    /// The step of the test that it tells.
    pub step: Option<usize>,
}

/// One check, told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story {
    /// `todo.tests.scenarios.numbers_start_at_one`.
    pub check: String,
    pub kind: &'static str,
    /// The name in words.
    pub title: String,
    /// The reasons somebody wrote on what it is about, each with the name it stands on.
    pub whys: Vec<(String, String)>,
    /// What a law or a property claims, before the run.
    pub claims: Vec<String>,
    pub lines: Vec<Line>,
    pub status: Status,
    /// How much it shows, or what is wrong, as a sentence.
    pub ends: String,
    /// The step at which it went wrong.
    pub broke_at: Option<usize>,
    /// Who calls what, in Mermaid; `None` for a row of a `fn` and for a law that nothing broke.
    pub diagram: Option<String>,
}

/// The story of each check that `names` mean, run once.
pub fn stories(loaded: &Loaded<Checked>, names: &[&str], config: Config) -> Result<Vec<Story>, String> {
    let checks = named(loaded, names)?;
    let mut runner = Runner::new(&loaded.program, config);
    Ok(checks.into_iter().map(|check| story(&loaded.program, check, &runner.check(check), config)).collect())
}

/// The story of one check, run once.
pub fn told(loaded: &Loaded<Checked>, check: Check, config: Config) -> Story {
    let mut runner = Runner::new(&loaded.program, config);
    story(&loaded.program, check, &runner.check(check), config)
}

/// The story of a check that was run.
pub(crate) fn story(program: &Checked, check: Check, judged: &Judged, config: Config) -> Story {
    let p = &program.prog;
    let e = English::of(p);
    let result = &judged.check;
    let info = p.info(check.decl());
    let mut out = Story {
        check: check.name(p),
        kind: check.kind().as_str(),
        title: words(&info.name),
        whys: Vec::new(),
        claims: Vec::new(),
        lines: Vec::new(),
        status: result.status,
        ends: ends(judged),
        broke_at: None,
        diagram: None,
    };
    let mut rules = Vec::new();
    match check {
        Check::Row(Table::Fn(f), i) => out.lines = row(e, f, i),
        Check::Row(Table::Test(t), _) | Check::Test(t) | Check::Property(t) => {
            let test = p.test(t);
            (out.lines, rules) = Scene::of(p, t).lines();
            out.claims = match check {
                Check::Row(_, i) => with(e, &test.params, &test.cases[i]),
                _ => test.params.iter().map(|x| format!("for {} {}", words(&x.name), e.any(&x.ty))).collect(),
            };
            out.diagram = Some(test_sequence(&Facts::of(p), t).to_mermaid());
            let at = result.diag.as_ref().and_then(|d| d.at.as_deref()?.strip_prefix("body.stmt["));
            out.broke_at = at.and_then(|at| at.split(']').next()?.parse().ok());
            if let Some(Counterexample::Args(args)) = judged.found.as_ref().map(|f| &f.case) {
                let args =
                    test.params.iter().zip(args).map(|(x, v)| format!("{} is {}", words(&x.name), e.given_to(x, v)));
                out.lines.splice(0..0, args.map(|text| Line { depth: 0, word: Word::Where, text, step: None }));
            }
        }
        Check::Law(l) => {
            let law = p.law(l);
            out.claims = claims(e, law);
            rules = law.trace().map(|(_, set)| set.rules.clone()).unwrap_or_default();
            let case = judged.found.as_ref().map(|f| &f.case);
            if let Some(case @ (Counterexample::Trace(_) | Counterexample::Pair(_))) = case {
                match retold(program, config, l, case) {
                    Ok(runs) => (out.lines, out.diagram) = run::lines(program, l, &runs, case),
                    Err(why) => {
                        let text = format!("the run that breaks it stops: {}", why.message);
                        out.lines.push(Line { depth: 0, word: Word::Then, text, step: None });
                    }
                }
            }
        }
    }
    let own = info.why.iter().map(|why| (info.name.clone(), why.clone()));
    let theirs = rules.iter().map(|r| &p.rule(*r).info);
    out.whys = own.chain(theirs.filter_map(|r| Some((r.name.clone(), r.why.clone()?)))).collect();
    out
}

/// How the check ended, as a sentence.
fn ends(judged: &Judged) -> String {
    let c = &judged.check;
    let Some(d) = &c.diag else {
        return match &c.evidence {
            Evidence::Example => "It holds.".into(),
            Evidence::Sampled(n) => format!("It held in all {n} runs that were tried. That is no proof."),
            Evidence::Traces(t) => {
                let of = if t.pairs.is_some() { "pairs of runs" } else { "runs" };
                format!(
                    "It held in all {} {of} of up to {} steps that were tried. That is no proof.",
                    t.judged, t.steps
                )
            }
            Evidence::Assumed(_) => "Nobody ran it here: it leans on code that only the finished software has.".into(),
        };
    };
    let but = match (&d.expected, &d.found) {
        (Some(want), Some(got)) => format!(": expected {want}, found {got}"),
        _ => String::new(),
    };
    let how = if c.status == Status::Blocked { "Nobody knows yet" } else { "It does not hold" };
    let from = match judged.found.as_ref().map(|f| &f.case) {
        Some(case) if case.drawn_start().is_some() => " Nobody looked whether calls lead to where it begins.",
        _ => "",
    };
    format!("{how}: {}{but}.{from}", d.message)
}

/// One row of the table of a `fn`.
fn row(e: English<'_>, f: FnId, i: usize) -> Vec<Line> {
    let f = e.p.func(f);
    let Some(case) = f.cases.get(i) else { return Vec::new() };
    let line = |word, text| Line { depth: 0, word, text, step: None };
    let mut out: Vec<Line> = with(e, &f.params, case).into_iter().map(|text| line(Word::Where, text)).collect();
    let gives = match &case.expect {
        Expect::Value(v) => format!("{} is {}", words(&f.info.name), e.expr(v)),
        Expect::Fail(x) => e.refused(&x.error.name, &[]),
    };
    out.push(line(Word::Then, gives));
    out
}

/// The arguments of a row, by name.
fn with(e: English<'_>, params: &[Param], case: &Case) -> Vec<String> {
    let given = params.iter().zip(case.args.iter()).filter_map(|(x, a)| Some((x, a.as_ref()?)));
    given.map(|(x, a)| format!("{} is {}", words(&x.name), e.expr(a))).collect()
}

/// What a law says, of each step or each moment where it is written so. A law that speaks of a trace as a whole is shown
/// as it is written.
fn claims(e: English<'_>, law: &LawDecl) -> Vec<String> {
    let mut out: Vec<String> = law.others().map(|x| format!("for {} {}", words(&x.name), e.any(&x.ty))).collect();
    let mut parts = vec![&law.body];
    while let Some(part) = parts.pop() {
        if let ExprKind::Binary(BinOp::And, a, b) = &part.kind {
            parts.extend([&**b, &**a]);
        } else {
            // Of two runs it says which of them it means.
            let each = each_moment(e, part).filter(|_| !law.is_of_pairs());
            out.push(each.unwrap_or_else(|| english::quoted(e.p.snippet(part.span))));
        }
    }
    out
}

/// `t.steps.all(s => ..)` and `t.states.all(s => ..)`.
fn each_moment(e: English<'_>, claim: &Expr) -> Option<String> {
    let ExprKind::Method { recv, name, args } = &claim.kind else { return None };
    let (ExprKind::Prop { name: of, .. }, "all", [Arg { value, .. }]) = (&recv.kind, name.as_str(), &args[..]) else {
        return None;
    };
    let ExprKind::Lambda(l) = &value.kind else { return None };
    let l = e.p.lambda(*l);
    let ([moment], LambdaBody::Expr(body)) = (&l.params[..], &l.body) else { return None };
    let (when, is) = match of.as_str() {
        "steps" => ("after every step", Moment::Step),
        "states" => ("at every moment", Moment::World),
        _ => return None,
    };
    let e = English { moment: Some((moment.as_str(), is)), ..e };
    Some(format!("{when}, {}", e.expr(body)))
}
