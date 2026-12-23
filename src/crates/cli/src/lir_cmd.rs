//! `spec-lang lir`: the program lowered to the LIR, as text or JSON, or run
//! by the LIR evaluator (`--eval`), one result per check.

use crate::args::{Args, SAMPLING};
use crate::render::{self, emit};
use spec_lang_diag::Diag;
use spec_lang_lir::eval::{Status, run_all};
use spec_lang_syntax::SourceMap;
use spec_lang_verbs::{Overlay, Project};
use spec_lang_wire::Object;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let eval = args.has("--eval");
    if let Some(flag) = SAMPLING.iter().chain(&["--digests"]).find(|f| !eval && args.has(f)) {
        return Err(format!("{flag} goes with --eval"));
    }
    let config = args.config()?;
    let (project, _) = args.project(0)?;
    let json = args.has("--json");
    let program = match Project::open(&project).and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded.program,
        Err(stopped) => return Ok(refused(stopped.errors(), stopped.sources(), json)),
    };
    let lir = match spec_lang_lir::lower(&program) {
        Ok(lir) => lir,
        Err(errors) => return Ok(refused(&errors, &program.prog.sources, json)),
    };
    if !eval {
        emit(&if json {
            format!("{}\n", spec_lang_lir::print::json::program(&lir))
        } else {
            spec_lang_lir::print::text::program(&lir)
        });
        return Ok(0);
    }
    let mut green = true;
    for r in run_all(&lir, config) {
        green &= r.status == Status::Pass || r.blocked_by_foreign();
        if json {
            let line = Object::new()
                .set("check", &r.name)
                .set("status", r.status.as_str())
                .set_opt("vacuous", r.vacuous.then_some(true))
                .set("diagnostic", r.diag.as_ref().map(|d| d.json(&program.prog.sources)))
                .set_opt("digest", r.digest.map(|d| d.to_string()));
            emit(&format!("{line}\n"));
        } else {
            let why: String = r.diag.iter().map(|d| d.human(&program.prog.sources)).collect();
            let verdict = if r.vacuous { "vacuous" } else { r.status.as_str() };
            emit(&format!("{verdict:<8} {}\n", r.name));
            why.lines().for_each(|line| emit(&format!("         {line}\n")));
        }
    }
    Ok(u8::from(!green))
}

/// Say why there is no LIR, one diagnostic a line with `--json`, and give the exit code.
fn refused(errors: &[Diag], sources: &SourceMap, json: bool) -> u8 {
    if json {
        errors.iter().for_each(|d| emit(&format!("{}\n", d.json(sources))));
    } else {
        emit(&render::indented(&render::diags(errors, sources)));
    }
    1
}
