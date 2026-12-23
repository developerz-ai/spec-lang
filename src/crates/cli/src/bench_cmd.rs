//! `spec-lang bench`: the time of a program's checks, as a table.

use crate::args::Args;
use crate::render::{self, complain, emit};
use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_verbs::bench::{Asked, Bench, Ended, beside, median, run as measure};
use spec_lang_verbs::build::Target;
use spec_lang_verbs::{Overlay, Project};
use std::path::PathBuf;

const TIMES: usize = 3;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let named = |t: &&str| Target::named(t).map_err(|names| format!("no printer for target {t:?}: {names}"));
    let targets = args.values("--target").iter().map(named).collect::<Result<Vec<_>, _>>()?;
    let times = match args.value("--times").map(str::parse::<usize>) {
        None => TIMES,
        Some(Ok(times)) if times > 0 => times,
        Some(_) => return Err("--times takes a number, at least 1".into()),
    };
    let (project, _) = args.project(0)?;
    let json = args.has("--json");
    let opened = Project::open(&project);
    let dir = opened.as_ref().map_or(PathBuf::new(), |p| beside(p.dir()));
    let out = args.value("--out").map_or(dir, PathBuf::from);
    let loaded = match opened.and_then(|p| p.check(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "bench", json)),
    };
    let spec_lang = std::env::current_exe().map_err(|e| format!("this command cannot find itself: {e}"))?;
    let config = args.config()?;
    let asked = Asked { interpreter: &spec_lang, project: &project, targets, times, config, out: &out };
    let bench = match measure(&loaded, &asked, &Store::of_user(), &mut |step| complain(&format!("{step}\n"))) {
        Ok(bench) => bench,
        Err(why) => return Ok(render::unanswered(&why, &loaded, "bench", json)),
    };
    if json {
        render::reply(bench.reply(&loaded));
    } else {
        emit(&table(&bench));
    }
    Ok(u8::from(!bench.ok()))
}

/// One line a side, with what the numbers are of.
fn table(bench: &Bench) -> String {
    let Bench { checks, interpreter, sides, config: Config { seed, runs, traces, steps, .. } } = bench;
    let of = median(interpreter);
    let row =
        |name: &str, built: &str, run: &str, share: &str| format!("  {name:<11}  {built:>8}  {run:>8}  {share:>11}\n");
    let mut out = row("", "to build", "run", "interpreter");
    out += &row("interpreter", "", &format!("{of:.2}"), "1");
    for side in sides {
        out += &match &side.ended {
            Ended::Ran { built, runs } => {
                let run = median(runs);
                let share = if of > 0.0 { format!("{:.3}", run / of) } else { String::new() };
                row(side.target, &format!("{built:.2}"), &format!("{run:.2}"), &share)
            }
            Ended::Not(why) => format!("  {:<11}  not run: {why}\n", side.target),
            Ended::Wrong(why) => format!("  {:<11}  wrong: {why}\n", side.target),
        };
    }
    let times = match interpreter.len() {
        1 => "one run".to_string(),
        n => format!("the median of {n} runs in turn"),
    };
    let checks = if *checks == 1 { "1 check".into() } else { format!("{checks} checks") };
    out + &format!(
        "\n{checks}, seed {seed}, {runs} runs of a property, {traces} traces of up to {steps} steps. Processor seconds, {times};\n\
         each side runs all checks one after another in one process. A side with a time gave the interpreter's answer\n\
         and digest for each. The interpreter reads and checks the program too.\n\
         Compare the runs of one table: it is processor time, not the clock's, so other work here changes it little.\n\
         A table of another machine, seed or size of sample is another measurement.\n"
    )
}
