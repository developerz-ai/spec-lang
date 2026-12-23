//! `spec-lang diff`: what two programs do differently, by the smallest input that shows it.

use crate::args::Args;
use crate::render::{self, complain, emit};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_syntax::SourceMap;
use spec_lang_verbs::diff::{NoSides, diff, sides};
use spec_lang_verbs::{Overlay, Project, test};
use std::path::Path;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (json, markdown) = (args.has("--json"), args.has("--markdown"));
    if json && markdown {
        return Err("--json and --markdown are two forms of one answer".into());
    }
    let config = args.config()?;
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let (old, new) = match args.words[..] {
        [old] => (old, None),
        [old, new] => (old, Some(new)),
        [] => return Err("name what to compare with: a folder, a .slg file or a commit".into()),
        [_, _, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    let here = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    let project = Project::nearest(&here);
    let project = if project == here { Path::new(".") } else { project };
    let sides = match sides(project, Path::new(""), old, new, &Overlay::new()) {
        Ok(sides) => sides,
        Err(why) => {
            match &why {
                _ if json => render::reply(why.reply("diff")),
                NoSides::Asked(why) => eprintln!("error: {why}"),
                NoSides::Stopped(_, stopped) => {
                    complain(&format!("{}\n{}", why.whose(), render::diags(stopped.errors(), stopped.sources())));
                }
            }
            return Ok(1);
        }
    };
    let [old, new] = &sides.loaded;
    let names = args.values("--only");
    let only = if names.is_empty() { Ok(Vec::new()) } else { test::declarations(new, &names) };
    let only = match only {
        Ok(only) => only,
        Err(why) => return Ok(render::unanswered(&why, new, "diff", json)),
    };
    let mut found = match diff(old, new, &only, config) {
        Ok(found) => found,
        Err(d) if json => return Ok(render::unanswered(&d.message, new, "diff", json)),
        Err(d) => return Ok(cannot_begin(&d)),
    };
    if args.has("--story") {
        found.retell(&sides, config, &store);
    }
    if json {
        render::reply(found.reply(&sides));
    } else {
        emit(&if markdown { found.markdown(&sides) } else { found.text(&sides) });
    }
    Ok(0)
}

/// One of the programs has no initial world: nothing can be asked of it.
fn cannot_begin(d: &Diag) -> u8 {
    complain(&format!("one of the programs cannot begin\n{}", d.human(&SourceMap::new())));
    1
}
