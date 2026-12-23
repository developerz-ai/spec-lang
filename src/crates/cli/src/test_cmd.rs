//! `spec-lang test`: parse, check, lint, test. A stage with errors is the last one; warnings are not errors.

use crate::args::Args;
use crate::ask;
use crate::render::{self, emit, tell};
use spec_lang_cache::{Store, Tested};
use spec_lang_testing::{CheckResult, Config, Listing, Status};
use spec_lang_verbs::build::Target;
use spec_lang_verbs::test::{self, NoParity, Parity, Suite};
use spec_lang_verbs::{Overlay, Project, Stage, Stopped};
use spec_lang_wire::Json;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How often `--watch` looks at the files.
const LOOK: Duration = Duration::from_millis(250);

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let asked = Asked::of(args)?;
    if !asked.watch {
        return Ok(asked.answer(Project::open(&asked.root)));
    }
    loop {
        let project = Project::open(&asked.root);
        let texts = project.as_ref().ok().map(Project::as_read);
        if !asked.json {
            render::anew();
        }
        asked.answer(project);
        while Project::open(&asked.root).ok().as_ref().map(Project::as_read) == texts {
            if render::nobody_reads() {
                return Ok(0);
            }
            std::thread::sleep(LOOK);
        }
    }
}

/// What a command line asks for.
struct Asked<'a> {
    root: PathBuf,
    /// The checks it names; none for all.
    names: Vec<&'a str>,
    since: Option<&'a str>,
    config: Config,
    seeds: Option<RangeInclusive<u64>>,
    on: Option<Target>,
    /// Try mutants of the declarations it names, instead of picking checks by them.
    mutate: bool,
    /// Look for what mends a red check.
    mends: bool,
    coverage: bool,
    /// A question about traces to answer instead, and the module whose rules they call.
    find: Option<(&'a str, Option<&'a str>)>,
    /// The handle of the counterexample to run instead.
    replay: Option<&'a str>,
    deny_warnings: bool,
    store: Store,
    json: bool,
    /// Say each check as soon as it has ended, before the reply. As text it is always so.
    stream: bool,
    /// Again at every change: a report has only what is not green.
    watch: bool,
}

impl<'a> Asked<'a> {
    fn of(args: &Args<'a>) -> Result<Self, String> {
        let config = args.config()?;
        let deny_warnings = match args.value("--deny") {
            None => false,
            Some("warnings") => true,
            Some(other) => return Err(format!("--deny takes `warnings`, found {other:?}")),
        };
        // Whoever asks for digests compares runs.
        let store = if args.has("--no-cache") || config.digests { Store::Off } else { Store::of_user() };
        let on = args.value("--on").map(Target::named).transpose()?;
        let seeds = args.value("--seeds").map(seeds).transpose()?;
        if seeds.is_some() && args.has("--seed") {
            return Err("--seeds names every seed, so it takes no --seed".into());
        }
        // The first of each cannot be asked for together with the others.
        for (one, others) in [
            ("--find", &["--replay", "--mutate", "--coverage", "--since", "--seeds", "--on"][..]),
            ("--replay", &["--mutate", "--coverage", "--since", "--seeds", "--on", "--no-cache"]),
            ("--mutate", &["--coverage", "--since", "--seeds", "--on"]),
            ("--coverage", &["--seeds"]),
            ("--stream", &["--find", "--replay", "--coverage", "--seeds"]),
        ] {
            if let Some(other) = others.iter().find(|f| args.has(one) && args.has(f)) {
                return Err(format!("{one} takes no {other}"));
            }
        }
        if args.has("--in") && !args.has("--find") {
            return Err("--in says where --find looks, so it takes one".into());
        }
        if args.has("--stream") && !args.has("--json") {
            return Err("--stream goes with --json: as text a check is always said as soon as it has ended".into());
        }
        let (root, names) = args.project_and_names()?;
        if let (Some(asks), Some(name)) = (["--find", "--replay"].iter().find(|f| args.has(f)), names.first()) {
            return Err(format!("{asks} runs no check by its name, found {name:?}"));
        }
        Ok(Asked {
            root,
            names: names.to_vec(),
            since: args.value("--since"),
            // The other side says what its checks saw.
            config: Config { digests: config.digests || on.is_some(), ..config },
            seeds,
            on,
            mutate: args.has("--mutate"),
            mends: !args.has("--no-mends"),
            coverage: args.has("--coverage"),
            find: args.value("--find").map(|question| (question, args.value("--in"))),
            replay: args.value("--replay"),
            deny_warnings,
            store,
            json: args.has("--json"),
            stream: args.has("--stream"),
            watch: args.has("--watch"),
        })
    }

    /// Say how the program does, and give the exit code.
    fn answer(&self, project: Result<Project, Stopped>) -> u8 {
        let read = project.and_then(|p| Ok((p.check_and_advise(&Overlay::new(), self.config, &self.store)?, p)));
        let (mut suite, project) = match read {
            Ok((loaded, project)) => (Suite::of(loaded, self.deny_warnings), project),
            Err(stopped) => {
                if self.json {
                    render::reply(stopped.reply("test"));
                } else {
                    tell(&stages_to(&stopped));
                    render::more(stopped.errors());
                }
                return 1;
            }
        };
        if let Some((question, module)) = self.find {
            return ask::find(&project, &suite, question, module, self.config, self.json);
        }
        if let Some(handle) = self.replay {
            return ask::again(&suite, handle, self.config, &self.store, self.json);
        }
        let chosen = if self.mutate {
            test::declarations(&suite.loaded, &self.names).map(|targets| (test::all(&suite.loaded), targets))
        } else {
            suite.chosen(&project, &self.names, self.since, &self.config).map(|chosen| (chosen, Vec::new()))
        };
        let (chosen, targets) = match chosen {
            Ok(chosen) => chosen,
            Err(why) => return render::unanswered(&why, &suite.loaded, "test", self.json),
        };
        if !self.json && (!self.watch || !suite.warnings.is_empty()) {
            tell(&stages_of(&suite));
        }
        let list = Mutex::new(Listing::of(&suite.loaded.program.prog, &chosen));
        let say = |c: &CheckResult| {
            let sources = &suite.loaded.program.prog.sources;
            if self.watch && c.status == Status::Pass {
                return;
            }
            if !self.json {
                tell(&list.lock().unwrap_or_else(PoisonError::into_inner).line(c, sources));
            } else if self.stream {
                emit(&format!("{}\n", Json::from(test::ended(c, sources))));
            }
        };
        let (mut tested, coverage) = match &self.seeds {
            _ if self.coverage => {
                let (tested, coverage) = suite.run_watched(&chosen, self.config);
                (tested, Some(coverage))
            }
            Some(seeds) => (suite.run_seeds(&chosen, self.config, seeds.clone(), &self.store), None),
            None => (suite.run_heard(&chosen, self.config, &self.store, &say), None),
        };
        // Which seed or which run is the last is known at the end.
        if self.coverage || self.seeds.is_some() {
            tested.report.checks.iter().for_each(say);
        }
        let list = list.into_inner().unwrap_or_else(PoisonError::into_inner);
        let before = suite.warnings.len();
        suite.explain(&project, &mut tested, self.config, &self.store, self.mends);
        let on = self.on.map(|target| (target, test::on(&project, &suite, &tested, target)));
        let green = suite.green(&tested) && on.as_ref().is_none_or(|(_, on)| test::agree(on));
        // Where a check is red without a change, red says nothing of one.
        let mutants = (self.mutate && tested.report.green())
            .then(|| test::mutants(&project, &suite.loaded, &targets, self.config, &self.store));
        if self.json {
            let mut reply = suite.reply(&tested);
            if let Some((target, on)) = &on {
                reply = test::with_parity(reply, *target, on, &suite.loaded.program.prog.sources);
            }
            if let Some(coverage) = &coverage {
                reply = test::with_coverage(reply, coverage, &suite.loaded.program.prog);
            }
            if let Some(mutants) = &mutants {
                reply = mutants.tell(reply);
            }
            render::reply(reply);
        } else {
            self.show(&suite, &tested, &list);
            tell(&render::diags(&suite.warnings[before..], &suite.loaded.program.prog.sources));
            if let Some((target, on)) = &on {
                tell(&parity(&suite, *target, on));
            }
            if let Some(coverage) = &coverage {
                emit(&render::coverage(coverage, &suite.loaded.program.prog));
            }
            if let Some(mutants) = &mutants {
                emit(&render::mutants(mutants));
            }
        }
        if !self.watch {
            // The process ends here, and takes the program with it as a whole.
            std::mem::forget(suite);
        }
        u8::from(!green)
    }

    /// How the checks ended, after their lines.
    fn show(&self, suite: &Suite, tested: &Tested, list: &Listing) {
        let mends = list.since(&tested.report.checks, &suite.loaded.program.prog.sources);
        if !mends.is_empty() {
            tell(&format!("mends\n{mends}"));
        }
        if self.watch {
            tell(&format!("{}\n", tested.report.summary()));
            return;
        }
        let status = if tested.report.green() { "ok" } else { "failure" };
        tell(&render::stage("test", status, &tested.report.settings()));
        tell(&render::counts(tested, &suite.loaded.program.prog));
        if let Some(seeds) = &self.seeds {
            let last = tested.report.config.seed;
            let how = if tested.report.green() { "green under each" } else { "red under the last" };
            emit(&format!("seeds {} to {last} were tried: {how}\n", seeds.start()));
        }
        match suite.not_chosen(tested) {
            0 => {}
            n => emit(&format!("{n} more checks were not asked for\n")),
        }
    }
}

/// `0..=19`.
fn seeds(text: &str) -> Result<RangeInclusive<u64>, String> {
    let range = text.split_once("..=").and_then(|(a, b)| Some(a.parse().ok()?..=b.parse().ok()?));
    range.filter(|r| !r.is_empty()).ok_or_else(|| format!("--seeds takes the first and the last, 0..=19, not {text}"))
}

fn parity(suite: &Suite, target: Target, on: &Result<Parity, NoParity>) -> String {
    let parity = match on {
        Ok(parity) => parity,
        Err(NoParity::Broken(why)) => return format!("on {}: {why}\n", target.name),
        Err(NoParity::Refused(errors)) => {
            let errors = render::diags(errors, &suite.loaded.program.prog.sources);
            return format!("on {}: it does not take the program\n{}", target.name, render::indented(&errors));
        }
    };
    let Parity { target, dir, same, diverges, not_transferable } = parity;
    let mut out = format!(
        "on {target}: {same} the same, {} diverge, {} not transferable; {}\n",
        diverges.len(),
        not_transferable.len(),
        dir.display()
    );
    for d in diverges {
        out += &format!("  diverges          {}: {} here, {} there\n", d.check, d.here, d.there);
    }
    not_transferable.iter().for_each(|check| out += &format!("  not transferable  {check}\n"));
    out
}

/// The stages up to the one with errors.
fn stages_to(stopped: &Stopped) -> String {
    let parsed = match stopped {
        _ if stopped.stage() == Stage::Parse => String::new(),
        Stopped::Loading { .. } => render::stage("parse", "ok", ""),
        Stopped::Checking { loaded, .. } => render::stage("parse", "ok", &render::count(loaded.files(), "file")),
    };
    let failed = render::stage(stopped.stage().as_str(), "error", &render::count(stopped.errors().len(), "error"));
    parsed + &failed + &render::indented(&render::diags(stopped.errors(), stopped.sources()))
}

/// The stages before the tests.
fn stages_of(suite: &Suite) -> String {
    let linted = match &suite.warnings[..] {
        [] => "ok",
        _ if suite.denied() => "error",
        _ => "warning",
    };
    let not_read: Vec<String> = suite.loaded.not_read.iter().map(|dir| format!("{}/", dir.display())).collect();
    let not_read = if not_read.is_empty() { String::new() } else { format!("; not read: {}", not_read.join(", ")) };
    [
        render::stage("parse", "ok", &(render::count(suite.loaded.files(), "file") + &not_read)),
        render::stage("check", "ok", "names, types, notes, effects"),
        render::stage("lint", linted, &render::count(suite.warnings.len(), "warning")),
        render::indented(&render::diags(&suite.warnings, &suite.loaded.program.prog.sources)),
    ]
    .concat()
}
