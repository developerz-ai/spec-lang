//! `spec-lang story`: a check in plain words, for whoever approves and does not read code.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_verbs::story::{self, stories};
use spec_lang_verbs::{Overlay, Project};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (json, markdown) = (args.has("--json"), args.has("--markdown"));
    if json && markdown {
        return Err("--json and --markdown are two forms of one answer".into());
    }
    let config = args.config()?;
    let (project, names) = args.project_and_names()?;
    if names.is_empty() {
        return Err("name a check, or a declaration or a module whose checks to tell".into());
    }
    let loaded = match Project::open(&project).and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "story", json)),
    };
    let told = match stories(&loaded, names, config) {
        Ok(told) => told,
        Err(why) => return Ok(render::unanswered(&why, &loaded, "story", json)),
    };
    if json {
        render::reply(story::reply(&loaded, &told));
    } else {
        let each: Vec<String> = told.iter().map(|s| if markdown { s.markdown() } else { s.text() }).collect();
        emit(&each.join("\n"));
    }
    Ok(0)
}
