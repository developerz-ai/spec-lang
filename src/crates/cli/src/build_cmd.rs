//! `spec-lang build`: the apps of a program, or its checks, as source of another language.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_verbs::build::{Target, apps, tests};
use spec_lang_verbs::{Overlay, Project, batch};
use std::path::{Path, PathBuf};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (app, targets, print_tests) = (args.value("--app"), args.values("--target"), args.has("--tests"));
    if args.has("--batch") {
        if app.is_some() || print_tests || args.has("--json") {
            return Err("--batch prints every program's checks: it takes no --app, --tests or --json".into());
        }
        let out = Path::new(args.value("--out").ok_or("--batch needs --out: the directory to write")?);
        let projects: Vec<String> = args.words.iter().map(|w| w.to_string()).collect();
        return Ok(match batch::run(&batch::plan(&projects, &targets)?, out, |line| emit(&format!("{line}\n"))) {
            Ok(all) => u8::from(!all),
            Err(why) => {
                eprintln!("error: {why}");
                1
            }
        });
    }
    let (project, _) = args.project(0)?;
    let target = match (targets.as_slice(), print_tests) {
        ([], false) => None,
        ([_], true) if app.is_some() => {
            return Err("--tests prints the checks of the program: it takes no --app".into());
        }
        ([t], true) => Some(Target::named(t).map_err(|names| format!("no printer for target {t:?}: {names}"))?),
        (_, true) => return Err("--tests needs one --target: the language to print the checks in".into()),
        (_, false) => {
            return Err("--target goes with --tests, for the checks; an app says its own: `@target(ts)`".into());
        }
    };
    let json = args.has("--json");
    let opened = Project::open(&project);
    let beside = opened.as_ref().map_or(PathBuf::new(), |p| p.dir().join("out"));
    let out = args.value("--out").map_or(beside, PathBuf::from);
    let loaded = match opened.and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "build", json)),
    };
    let built = match target {
        Some(target) => tests(&loaded, target, &out, &Store::of_user()),
        None => match apps(&loaded, app, &out, &Store::of_user()) {
            Ok(built) => built,
            Err(why) => return Ok(render::unanswered(&why, &loaded, "build", json)),
        },
    };
    if json {
        render::reply(built.reply(&loaded));
    } else {
        emit(&render::own_libraries(&built.stand_ins));
        built.outputs.iter().for_each(|o| emit(&render::output(o)));
        render::complain(&render::diags(&built.errors, &loaded.program.prog.sources));
    }
    Ok(u8::from(!built.errors.is_empty()))
}
