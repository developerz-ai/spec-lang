//! `spec-lang run`: a call or a question, tried from the initial world on.

use crate::args::Args;
use crate::render::{self, complain, emit, tell};
use spec_lang_testing::Config;
use spec_lang_verbs::run::{NotRun, Ran, read, run as look};
use spec_lang_verbs::{Overlay, Project};
use std::path::{Path, PathBuf};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    // Of the words only a directory or a file is a project: `cards.buy` is a rule.
    let (root, words) = match args.words.split_first() {
        Some((first, rest)) if Path::new(first).is_dir() || first.ends_with(".slg") => (PathBuf::from(first), rest),
        _ => (args.nearest()?, args.words.as_slice()),
    };
    let json = args.has("--json");
    let project = match Project::open(&root) {
        Ok(project) => project,
        Err(stopped) => return Ok(render::stopped(&stopped, "run", json)),
    };
    let line = read(&project, words, args.value("--in"));
    match line.and_then(|line| look(&project, &[line], Config::default())) {
        Ok(ran) if json => {
            let Ok(loaded) = project.load(&Overlay::new()) else { return Ok(1) };
            render::reply(ran.reply(&loaded));
            Ok(u8::from(ran.stopped.is_some()))
        }
        Ok(ran) => Ok(u8::from(!show(&ran, 0))),
        Err(why) => {
            say(why, json);
            Ok(1)
        }
    }
}

/// Print what the statements from the number `from` on did, and say whether they all ended.
pub fn show(ran: &Ran, from: usize) -> bool {
    emit(&render::did(ran.did.get(from..).unwrap_or_default()));
    if let Some(d) = &ran.stopped {
        tell(&d.human(&ran.sources));
    }
    ran.stopped.is_none()
}

/// Say why nothing ran.
pub fn say(why: NotRun, json: bool) {
    match why {
        NotRun::Asked(why) => complain(&format!("error: {why}\n")),
        NotRun::Program(stopped) => drop(render::stopped(&stopped, "run", json)),
        NotRun::Typed(errors, sources) => complain(&render::diags(&errors, &sources)),
    }
}
