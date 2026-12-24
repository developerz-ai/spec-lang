//! `--find`: a run on which a question about traces is true, or none among so many.

use super::Suite;
use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_diag::contract::Counterexample;
use spec_lang_ir::laws::from_outside;
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::{DeclRef, ModuleId, Program, RuleId};
use spec_lang_testing::{Config, Evidence};
use spec_lang_types::Checked;
use spec_lang_wire::Object;

/// What a search came to.
#[derive(Debug)]
pub enum Answer {
    /// The shortest run that was found, from the initial world on.
    Found(Counterexample),
    /// None, among so many traces of up to so many steps.
    NotAmong { traces: u32, steps: u32 },
}

/// A search, and what it left out.
#[derive(Debug)]
pub struct Search {
    pub answer: Answer,
    /// Rules of the module that no trace calls, because only a backend runs them.
    pub left_out: Vec<String>,
}

/// Why there is no answer.
#[derive(Debug)]
pub enum NoAnswer {
    /// The words do not say what to search.
    Asked(String),
    /// The question is no `Bool` about a trace `t`, or its answer stops with an error.
    Broken(Box<Stopped>),
    Stopped(Box<(Loaded<Checked>, Diag)>),
}

/// Look for a trace `t` of the rules of `module` that may be called from outside on which `question` is true.
pub fn find(
    project: &Project,
    loaded: &Loaded<Checked>,
    question: &str,
    module: Option<&str>,
    config: Config,
) -> Result<Search, NoAnswer> {
    let p = &loaded.program.prog;
    let id = searched(p, module).map_err(NoAnswer::Asked)?;
    let own = p.module(id).decls.iter().filter_map(|d| if let DeclRef::Rule(r) = d { Some(*r) } else { None });
    // One that only other rules call is called by them, with what they give it.
    let outside = from_outside(p);
    let (left_out, rules): (Vec<RuleId>, Vec<RuleId>) =
        own.filter(|r| outside.contains(r)).partition(|r| reaches_foreign(p, *r));
    let name = |r: &RuleId| p.rule(*r).info.name.clone();
    let Some(first) = rules.first() else {
        return Err(NoAnswer::Asked(format!("only a backend runs the rules of {}", p.module(id).name)));
    };
    let traced = rules.iter().map(name).collect::<Vec<_>>().join(" | ");
    let file = p.rule(*first).info.span.file;
    let text = p.sources.get(file).map(|f| f.text.to_string()).unwrap_or_default();
    let path = p.sources.get(file).and_then(|f| project.path_of(&f.path));
    let path = path.ok_or_else(|| NoAnswer::Asked(format!("{} is no file of the project", p.module(id).name)))?;
    let mut law = "found".to_string();
    while text.contains(&law) || question.contains(&law) {
        law.push('_');
    }
    // Of a trace that is too short for `t.states[9]` the question is not true.
    let asked = format!("{text}\nlaw {law}(t: Trace[{traced}]) =\n  not ((\n{question}\n  ) else false);\n");
    let loaded = project.check(&Overlay::from([(path, Some(asked))])).map_err(|s| NoAnswer::Broken(Box::new(s)))?;
    let suite = Suite::of(loaded, false);
    let q = &suite.loaded.program.prog;
    let check = super::all(&suite.loaded).into_iter().find(|c| q.info(c.decl()).name == law);
    let check = check.ok_or_else(|| NoAnswer::Asked("the question is more than one expression".into()))?;
    let tested = suite.run_some(&[check], Config { reached_only: true, ..config }, &Store::Off);
    let result = tested.report.checks.into_iter().next();
    let answer = match result.map(|r| (r.diag, r.evidence)) {
        Some((None, Evidence::Traces(t))) => Answer::NotAmong { traces: t.judged, steps: config.steps },
        Some((Some(Diag { code: "F-LAW", counterexample: Some(c), .. }), _)) => Answer::Found(c),
        Some((Some(d), _)) => return Err(NoAnswer::Stopped(Box::new((suite.loaded, d)))),
        _ => return Err(NoAnswer::Asked("the search ended without a result".into())),
    };
    Ok(Search { answer, left_out: left_out.iter().map(name).collect() })
}

/// The module to search: the one that is named, else the only one with rules.
fn searched(p: &Program, module: Option<&str>) -> Result<ModuleId, String> {
    let has_rules = |id: &ModuleId| p.module(*id).decls.iter().any(|d| matches!(d, DeclRef::Rule(_)));
    let own = p.modules.iter().filter(|m| m.library.is_none()).map(|m| m.id).filter(has_rules);
    let own: Vec<ModuleId> = own.collect();
    let names = || own.iter().map(|id| p.module(*id).name.as_str()).collect::<Vec<_>>().join(", ");
    match (module, &own[..]) {
        (None, [only]) => Ok(*only),
        (_, []) => Err("the program has no rule, so it has no trace".into()),
        (None, _) => Err(format!("--in names the module whose rules are called: {}", names())),
        (Some(name), _) => own
            .iter()
            .find(|id| p.module(**id).name == name)
            .copied()
            .ok_or_else(|| format!("no module {name:?} with rules; there are: {}", names())),
    }
}

impl Search {
    pub fn reply(self, loaded: &Loaded<Checked>, question: &str) -> Reply {
        let result = Object::new().set("find", question);
        let (ok, result, seen) = match self.answer {
            Answer::Found(c) => (true, result.set("found", true), Some(c)),
            Answer::NotAmong { traces, steps } => {
                (false, result.set("found", false).set("traces", traces).set("steps", steps), None)
            }
        };
        let left_out = Some(&self.left_out).filter(|rules| !rules.is_empty());
        let result = result.set_opt("run", seen.map(|c| c.json())).set_opt("notCalled", left_out);
        Reply::about(loaded, "test", ok, result, Diagnostics::default())
    }
}

impl NoAnswer {
    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        match self {
            NoAnswer::Asked(why) => Reply::unanswered(loaded, "test", why),
            NoAnswer::Broken(stopped) => stopped.reply("test"),
            NoAnswer::Stopped(at) => {
                let (loaded, d) = &**at;
                let diagnostics = Diagnostics::of(std::slice::from_ref(d), &loaded.program.prog.sources);
                Reply::about(loaded, "test", false, Object::new(), diagnostics)
            }
        }
    }
}
