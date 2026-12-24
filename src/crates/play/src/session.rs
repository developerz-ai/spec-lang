//! An open program: loaded, checked and linted once, then run one
//! declaration at a time. The stages are those of `spec-lang test`.

use crate::replay;
use crate::shape::{arr, diagnostic, place};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, LibPath, Program, load_sources_with};
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_testing::{Config, Judged, Runner, plan};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};

/// One file of a program: its path (`todo/board.slg`, which names the module) and its text.
pub type Source = (String, String);

/// A program without errors, and the declarations that check it.
#[derive(Debug)]
pub struct Session {
    pub(crate) program: Checked,
    pub(crate) plan: Vec<DeclRef>,
}

/// What opening a program gives: a session when it has no errors, and always
/// `{stage, diagnostics, units}`, where `stage` is the last one reached:
/// `parse` or `check` when it stopped there, else `ready`.
pub fn open(sources: &[Source]) -> (Option<Session>, Json) {
    let prog = match load(sources) {
        Ok(prog) => prog,
        Err((map, errors)) => {
            let parse = |d: &Diag| d.code.starts_with("E-PARSE") || d.code == "E-LOAD";
            let stage = if errors.iter().any(parse) { "parse" } else { "check" };
            return (None, opened(stage, &map, &errors, Json::Arr(Vec::new())));
        }
    };
    let program = match spec_lang_check::check(prog) {
        Ok(program) => program,
        Err(f) => return (None, opened("check", &f.prog.sources, &f.errors, Json::Arr(Vec::new()))),
    };
    let prog = &program.prog;
    let warnings = spec_lang_check::lint(prog, &program.typed);
    let plan = plan(prog);
    let units = arr(&plan, |d| unit(prog, *d));
    let json = opened("ready", &prog.sources, &warnings, units);
    (Some(Session { program, plan }), json)
}

/// The program of these files, or its errors with the texts they point into.
pub(crate) fn load(sources: &[Source]) -> Result<Program, (SourceMap, Vec<Diag>)> {
    let module = |path: &str| path.trim_end_matches(".slg").replace('/', ".");
    let sources = sources.iter().map(|(path, text)| (module(path), path.clone(), text.clone())).collect();
    load_sources_with(sources, &LibPath::bundled()).map_err(|f| (f.sources, f.errors))
}

/// The program with `text` in the place of what stands at `span`; `None` when it has errors then.
pub(crate) fn edited(p: &Program, sources: &[Source], span: Span, text: &str) -> Option<Checked> {
    let file = p.sources.get(span.file)?;
    let mut sources = sources.to_vec();
    let (_, own) = sources.iter_mut().find(|(path, _)| *path == file.path)?;
    own.replace_range(span.lo as usize..span.hi as usize, text);
    spec_lang_check::check(load(&sources).ok()?).ok()
}

fn opened(stage: &str, map: &SourceMap, diags: &[Diag], units: Json) -> Json {
    let json =
        Object::new().set("stage", stage).set("diagnostics", arr(diags, |d| diagnostic(map, d))).set("units", units);
    json.into()
}

/// A declaration that has checks: `{decl, name, kind, place, why?}`.
fn unit(p: &Program, d: DeclRef) -> Object {
    let info = p.info(d);
    let kind = match d {
        DeclRef::Law(_) => "law",
        DeclRef::Test(t) if p.test(t).cases.is_empty() && p.test(t).params.is_empty() => "test",
        DeclRef::Test(t) if p.test(t).cases.is_empty() => "property",
        _ => "case",
    };
    Object::new()
        .set("decl", p.qualified(info))
        .set("name", &info.name)
        .set("kind", kind)
        .set("place", place(&p.sources, info.name_span))
        .set_opt("why", info.why.as_ref())
}

impl Session {
    /// How many declarations have checks: the units [`Self::run`] takes.
    pub fn units(&self) -> usize {
        self.plan.len()
    }

    /// Run every check of one declaration: `{checks, replay?}`, with a replay
    /// of the first broken check that can be stepped through. A law tries
    /// `traces` traces, `None` for as many as `spec-lang test`: trace number
    /// n is the same whatever the count, so a few first find what all of them would.
    pub fn run(&self, unit: usize, traces: Option<u32>) -> Json {
        let Some(&decl) = self.plan.get(unit) else { return Json::Null };
        let cfg = config();
        let cfg = Config { traces: traces.unwrap_or(cfg.traces), ..cfg };
        let mut runner = Runner::new(&self.program, cfg);
        let judged = runner.run(decl);
        let replay = judged
            .iter()
            .find(|j| j.check.diag.is_some())
            .and_then(|j| replay::of(&self.program, &mut runner, decl, j.found.as_ref().map(|f| &f.case)));
        Object::new()
            .set("checks", arr(&judged, |j| check(&self.program.prog.sources, j)))
            .set_opt("replay", replay)
            .into()
    }

    /// Step through a test that takes no arguments, whether it holds or not.
    pub fn replay(&self, unit: usize) -> Json {
        let Some(&decl) = self.plan.get(unit) else { return Json::Null };
        let mut runner = Runner::new(&self.program, config());
        replay::of(&self.program, &mut runner, decl, None).into()
    }
}

/// The defaults of `spec-lang test`, on one thread: a page's worker has no others, and results never depend on the number.
pub(crate) fn config() -> Config {
    Config { jobs: 1, ..Config::default() }
}

fn check(map: &SourceMap, j: &Judged) -> Object {
    let c = &j.check;
    Object::new()
        .set("kind", c.kind.as_str())
        .set("decl", &c.decl)
        .set("label", &c.label)
        .set("status", c.status.as_str().to_lowercase())
        .set("evidence", c.evidence.to_string())
        .set_opt("diagnostic", c.diag.as_ref().map(|d| diagnostic(map, d)))
}
