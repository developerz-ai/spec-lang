//! `spec-lang doctor`: what this machine has to build printed code with.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_verbs::{Overlay, Project, doctor};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (root, _) = args.project(0)?;
    let tools = doctor::tools();
    let project = Project::open(&root);
    let none = project.as_ref().is_ok_and(Project::is_empty);
    let loaded = project.and_then(|p| p.load(&Overlay::new()));
    let apps = loaded.as_ref().map(doctor::apps).unwrap_or_default();
    let unmet: Vec<_> = doctor::unmet(&tools, &apps).collect();
    let cannot = !unmet.is_empty() || !(doctor::APPS_RUN || apps.is_empty());
    if args.has("--json") {
        emit(&format!("{}\n", doctor::json(&tools, &apps)));
        return Ok(u8::from(cannot));
    }
    let mut out = format!("{}\n", crate::version());
    out += "`test`, `view`, `edit` and `run` need nothing else. `build` prints source, which is built with:\n\n";
    for f in &tools {
        let says = match (&f.version, &f.lacks) {
            (Some(version), None) => format!("ok       {version}"),
            (Some(version), Some(lacks)) => format!("old      {version}; {lacks}"),
            (None, Some(lacks)) if f.silent => format!("silent   {lacks}"),
            (None, Some(lacks)) => format!("missing  {lacks}"),
            (None, None) => String::new(),
        };
        out += &format!("  {:<6} {:<6} {says}\n", f.target, f.tool);
    }
    match &loaded {
        Err(_) if none => out += "\nThere is no program here: `spec-lang init` begins one\n",
        Err(stopped) => {
            emit(&out);
            emit("\nThe program here has errors, so what its apps need is not known:\n");
            emit(&render::diags(stopped.errors(), stopped.sources()));
            return Ok(1);
        }
        Ok(_) if apps.is_empty() => {}
        Ok(_) => {
            out += "\n";
            for (app, target) in &apps {
                let lacks: Vec<&str> = unmet.iter().filter(|(a, _)| a == app).map(|(_, f)| f.tool).collect();
                let can = if !doctor::APPS_RUN {
                    "runs on Linux and macOS, not on Windows".into()
                } else if lacks.is_empty() {
                    "can be built here".into()
                } else {
                    format!("needs {}", lacks.join(" and "))
                };
                out += &format!("{app} is an app in {target}: {can}\n");
            }
        }
    }
    emit(&out);
    Ok(u8::from(cannot))
}
