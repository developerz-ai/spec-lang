//! `spec-lang test`: parse, check, lint, test. A stage with errors is the last one; warnings are not errors.

use crate::args::{Args, SAMPLING};
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::{Overlay, Project, Stage, Stopped};

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &["--json", "--digests", "--no-cache"], &[&SAMPLING[..], &["--deny"]].concat())?;
    let config = args.config()?;
    let deny_warnings = match args.value("--deny") {
        None => false,
        Some("warnings") => true,
        Some(other) => return Err(format!("--deny takes `warnings`, found {other:?}")),
    };
    // Whoever asks for digests compares runs.
    let store = if args.has("--no-cache") || config.digests { Store::Off } else { Store::of_user() };
    let (project, _) = args.project(0)?;
    let json = args.has("--json");
    let suite = match Project::open(&project).and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => Suite::of(loaded, deny_warnings),
        Err(stopped) => {
            if json {
                render::reply(stopped.reply("test"));
            } else {
                emit(&stages_to(&stopped));
            }
            return Ok(1);
        }
    };
    if !json {
        emit(&stages_of(&suite));
    }
    let tested = suite.run(config, &store);
    if json {
        render::reply(suite.reply(&tested));
    } else {
        let status = if tested.report.green() { "ok" } else { "failure" };
        emit(&render::stage("test", status, &tested.report.settings()));
        emit(&render::report(&tested, &suite.loaded.program.prog.sources));
    }
    Ok(u8::from(!suite.green(&tested)))
}

/// The stages up to the one with errors.
fn stages_to(stopped: &Stopped) -> String {
    let parsed = match stopped {
        _ if stopped.stage() == Stage::Parse => String::new(),
        Stopped::Loading { .. } => render::stage("parse", "ok", ""),
        Stopped::Checking { loaded, .. } => render::stage("parse", "ok", &format!("{} files", loaded.files())),
    };
    let failed = render::stage(stopped.stage().as_str(), "error", &format!("{} errors", stopped.errors().len()));
    parsed + &failed + &render::indented(&render::diags(stopped.errors(), stopped.sources()))
}

/// The stages before the tests.
fn stages_of(suite: &Suite) -> String {
    let linted = match &suite.warnings[..] {
        [] => "ok",
        _ if suite.denied() => "error",
        _ => "warning",
    };
    [
        render::stage("parse", "ok", &format!("{} files", suite.loaded.files())),
        render::stage("check", "ok", "names, notes, guards, arity, state ownership, effects, defaults"),
        render::stage("lint", linted, &format!("{} warnings", suite.warnings.len())),
        render::indented(&render::diags(&suite.warnings, &suite.loaded.program.prog.sources)),
    ]
    .concat()
}
