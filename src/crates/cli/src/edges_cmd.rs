//! `spec-lang edges`: the last call on one side of each choice and the first on the other, and the rows that pin them.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_verbs::{Overlay, Project, edges};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let json = args.has("--json");
    let config = args.config()?;
    let (project, names) = args.project(1)?;
    let [name] = names else { return Err("name a fn or a rule".into()) };
    let loaded = match Project::open(&project).and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "edges", json)),
    };
    match edges::of(&loaded, name, config) {
        Ok(found) if json => render::reply(found.reply(&loaded)),
        Ok(found) => emit(&found.text()),
        Err(why) => return Ok(render::unanswered(&why, &loaded, "edges", json)),
    }
    Ok(0)
}
