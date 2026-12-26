//! `spec-lang ask`: what the program does that no check says, as questions to a person.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_verbs::ask::{ask, in_file};
use spec_lang_verbs::test::declarations;
use spec_lang_verbs::{Overlay, Project};
use std::path::{Path, PathBuf};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let json = args.has("--json");
    let config = args.config()?;
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let (root, names) = args.project_and_names()?;
    let (root, file) = of_a_project(root);
    let read = Project::open(&root).and_then(|p| Ok((p.check(&Overlay::new())?, p)));
    let (loaded, project) = match read {
        Ok(read) => read,
        Err(stopped) => return Ok(render::stopped(&stopped, "ask", json)),
    };
    let decls = match &file {
        Some(file) if names.is_empty() => in_file(&project, &loaded, file),
        Some(_) => Err("name a file or declarations, not both".into()),
        None => declarations(&loaded, names),
    };
    match decls.and_then(|decls| ask(&project, &loaded, &decls, config, &store)) {
        Ok(asked) if json => render::reply(asked.reply(&loaded)),
        Ok(asked) => emit(&asked.text()),
        Err(why) => return Ok(render::unanswered(&why, &loaded, "ask", json)),
    }
    Ok(0)
}

/// A file of a project means that file, one of none is a program of its own.
pub fn of_a_project(root: PathBuf) -> (PathBuf, Option<PathBuf>) {
    let is_file = root.extension().is_some_and(|x| x == "slg");
    let whole = Project::nearest(root.parent().unwrap_or(&root));
    match root.strip_prefix(whole) {
        Ok(file) if is_file && Project::is_marked(whole) => {
            let dir = if whole.as_os_str().is_empty() { Path::new(".") } else { whole };
            (dir.to_path_buf(), Some(file.to_path_buf()))
        }
        _ if is_file => above(&root).unwrap_or((root, None)),
        _ => (root, None),
    }
}

/// The same for a file whose project is above the current directory, which `shop/stock.slg` does not say.
fn above(file: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    let (file, here) = (std::path::absolute(file).ok()?, std::env::current_dir().ok()?);
    let whole = Project::nearest(file.parent()?);
    let up = here.strip_prefix(whole).ok().filter(|_| Project::is_marked(whole))?.components().count();
    Some((std::iter::repeat_n("..", up).collect(), Some(file.strip_prefix(whole).ok()?.to_path_buf())))
}
