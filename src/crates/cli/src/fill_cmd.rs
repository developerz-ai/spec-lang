//! `spec-lang fill`: bodies for a hole, each held against the checks, and the question where they differ.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_syntax::SourceMap;
use spec_lang_verbs::edit::propose;
use spec_lang_verbs::fill::{self, Tries};
use spec_lang_verbs::{Overlay, Project, Reply};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let json = args.has("--json");
    let tries = Tries::default();
    let steps = match args.number("--budget", tries.steps)? {
        0 => return Err("--budget: at least 1, or nothing is tried".into()),
        steps => steps,
    };
    let tries = Tries { steps, config: args.config()?, ..tries };
    let chosen: Option<usize> = args.value("--write").map(|_| args.number("--write", 0)).transpose()?;
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let (root, names) = args.project_and_names()?;
    let name = match names {
        [] => None,
        [one] => Some(*one),
        [_, extra, ..] => return Err(format!("unexpected argument {extra:?}: one hole at a time")),
    };
    let nothing = Overlay::new();
    let read = Project::open(&root).and_then(|p| Ok((p.check(&nothing)?, p)));
    let (loaded, mut project) = match read {
        Ok(read) => read,
        Err(stopped) => return Ok(render::stopped(&stopped, "fill", json)),
    };
    if name.is_none() && chosen.is_none() {
        let all = fill::missing(&loaded);
        if all.len() != 1 {
            let _: () = if json { render::reply(fill::reply_of(&loaded, &all)) } else { emit(&fill::listed(&all)) };
            return Ok(0);
        }
    }
    let filled = match fill::fill(&project, &nothing, &loaded, name, tries, &store) {
        Ok(filled) => filled,
        Err(why) => return Ok(render::unanswered(&why, &loaded, "fill", json)),
    };
    let said = |written: Option<usize>| match written {
        _ if json => render::reply(filled.reply(&loaded, written)),
        Some(n) => emit(&format!("written: {}\n", filled.bodies.get(n - 1).map_or("", |c| c.body.as_str()))),
        None => emit(&filled.text()),
    };
    match chosen {
        None => said(None),
        Some(n) => {
            let request = match filled.chosen(n) {
                Ok(request) => request,
                Err(why) => return Ok(render::unanswered(&why, &loaded, "fill", json)),
            };
            let proposal = propose(&project, &nothing, request)
                .map_err(|_| "the body that was found cannot be put there: this is a bug of `fill`".to_string())?;
            if let Err(why) = project.commit(&proposal.edits) {
                if json {
                    render::reply(Reply::lost("fill", &why));
                } else {
                    render::complain(&why.human(&SourceMap::new()));
                }
                return Ok(1);
            }
            said(Some(n));
        }
    }
    Ok(u8::from(filled.bodies.is_empty()))
}
