//! `spec-lang build`: the apps of a program, or its checks, as source of another language.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_verbs::build::{Target, apps, tests};
use spec_lang_verbs::{Overlay, Project, batch};
use std::path::Path;

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &["--tests", "--batch", "--json"], &["--app", "--target", "--out"])?;
    let out = Path::new(args.value("--out").ok_or("--out names the directory to write")?);
    let (app, targets, print_tests) = (args.value("--app"), args.values("--target"), args.has("--tests"));
    if args.has("--batch") {
        if app.is_some() || print_tests || args.has("--json") {
            return Err("--batch prints every program's checks: it takes no --app, --tests or --json".into());
        }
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
        _ => return Err("--tests and one --target go together".into()),
    };
    let json = args.has("--json");
    let loaded = match Project::open(&project).and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "build", json)),
    };
    let built = match target {
        Some(target) => tests(&loaded, target, out),
        None => match apps(&loaded, app, out) {
            Ok(built) => built,
            Err(why) => return Ok(render::unanswered(&why, &loaded, "build", json)),
        },
    };
    if json {
        render::reply(built.reply(&loaded));
    } else {
        built.outputs.iter().for_each(|o| emit(&render::output(o)));
        eprint!("{}", render::diags(&built.errors, &loaded.program.prog.sources));
    }
    Ok(u8::from(!built.errors.is_empty()))
}
