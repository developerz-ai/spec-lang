//! `spec-lang test`: parse, check, lint, test. A stage with errors is the last one; warnings are not errors.

use crate::args::Args;
use crate::ask;
use crate::render::{self, emit, tell};
use crate::screen;
use crate::watch::Watch;
use spec_lang_cache::{Follow, Stops, Store, Tested};
use spec_lang_ir::{DeclRef, stand_ins};
use spec_lang_testing::{Broke, Check, CheckResult, Config, Coverage, Heard, Listing, Status};
use spec_lang_verbs::build::Target;
use spec_lang_verbs::reading::{Places, Reading};
use spec_lang_verbs::test::{self, Mutants, NoParity, Parity, Suite};
use spec_lang_verbs::{Overlay, Project, Reply, Stage, Stopped};
use spec_lang_wire::{Json, shown};
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// Under the first report that is green after a red one: what green does not say.
const NEXT: &str = "what would these checks not notice? `spec-lang test --mutate`\n";

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let asked = Asked::of(args)?;
    Ok(if asked.watch {
        asked.keep_watch()
    } else {
        asked.answer(Project::open(&asked.root), &|| false).map_or(1, |ended| u8::from(!ended.green))
    })
}

/// How a run ended.
struct Ended {
    green: bool,
    /// For whoever watches: its last line.
    says: String,
    /// And what stands with it on a screen.
    body: String,
}

/// Who reads the answer as text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// It is asked for once: all of it is said.
    Once,
    /// Again at every change, what is not green: each run stands behind the one before.
    Log,
    /// The same, each in the place of the one before.
    Screen,
}

/// What came of the checks, and of what else was asked.
struct Outcome {
    tested: Tested,
    /// The names of the checks that were said when they ended, in that order.
    said: Vec<String>,
    /// What is known of them since.
    mends: String,
    coverage: Option<Coverage>,
    on: Option<(Target, Result<Parity, NoParity>)>,
    mutants: Option<Mutants>,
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
    /// End with the first check that fails.
    fail_fast: bool,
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
    /// Again at every change.
    watch: bool,
    reader: Reader,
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
            ("--find", &["--replay", "--mutate", "--coverage", "--since", "--seeds", "--on", "--watch"][..]),
            ("--replay", &["--mutate", "--coverage", "--since", "--seeds", "--on", "--no-cache", "--watch"]),
            ("--mutate", &["--coverage", "--since", "--seeds", "--on"]),
            ("--coverage", &["--seeds"]),
            ("--fail-fast", &["--find", "--replay", "--coverage", "--on"]),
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
            fail_fast: args.has("--fail-fast"),
            coverage: args.has("--coverage"),
            find: args.value("--find").map(|question| (question, args.value("--in"))),
            replay: args.value("--replay"),
            deny_warnings,
            store,
            json: args.has("--json"),
            stream: args.has("--stream"),
            watch: args.has("--watch"),
            reader: match args.has("--watch") {
                false => Reader::Once,
                true if screen::is_one() && !args.has("--json") => Reader::Screen,
                true => Reader::Log,
            },
        })
    }

    /// Say how the program does, and say it again whenever a file of it says something else. It ends when nobody reads.
    fn keep_watch(&self) -> u8 {
        let mut files = Watch::default();
        let mut before: Option<Reading> = None;
        let mut number = 0;
        while !render::nobody_reads() {
            // Watched first and read then: what changes between the two is heard of.
            files.follow(Places::of(&self.root));
            let project = Project::open(&self.root);
            let now = Reading::of(&self.root, &project);
            if before.as_ref() == Some(&now) {
                files.wait();
                continue;
            }
            let changed = before.take().map(|before| now.changed(&before)).unwrap_or_default();
            let now = before.insert(now);
            number += 1;
            let run = title(number, &changed);
            match self.reader {
                _ if self.json && !self.stream => {}
                _ if self.json => emit(&format!("{}\n", Json::from(test::begins(number, &changed)))),
                Reader::Screen => screen::begin(&run),
                _ => emit(&format!("{run}\n")),
            }
            let is_other = || Reading::of(&self.root, &Project::open(&self.root)) != *now;
            // The answer is about what was read, and not about what somebody writes meanwhile: that is the next one's.
            let project = project.map(|p| p.as_read(now));
            let ended = files.during(is_other, |stops| self.answer(project, stops));
            // One that a save has ended says nothing: the next one is about the files as they are.
            let Some(Ended { green, says, body }) = ended else { continue };
            match self.reader {
                _ if self.json => {}
                Reader::Screen => screen::end(&format!("{run}: {says}"), green, &body),
                _ => emit(&format!("{says}\n")),
            }
        }
        0
    }

    /// Say how the program does. `None`: `stops` has ended it.
    fn answer(&self, project: Result<Project, Stopped>, stops: Stops<'_>) -> Option<Ended> {
        let read = project.and_then(|p| Ok((p.check_and_advise(&Overlay::new(), self.config, &self.store)?, p)));
        let (mut suite, project) = match read {
            Ok((loaded, project)) => (Suite::of(loaded, self.deny_warnings), project),
            Err(stopped) => return Some(self.stopped(&stopped)),
        };
        let code = |code: u8| Some(Ended { green: code == 0, says: String::new(), body: String::new() });
        if let Some((question, module)) = self.find {
            return code(ask::find(&project, &suite, question, module, self.config, self.json));
        }
        if let Some(handle) = self.replay {
            return code(ask::again(&suite, handle, self.config, &self.store, self.json));
        }
        let chosen = if self.mutate {
            test::declarations(&suite.loaded, &self.names).map(|targets| (test::all(&suite.loaded), targets))
        } else {
            suite.chosen(&project, &self.names, self.since, &self.config).map(|chosen| (chosen, Vec::new()))
        };
        let (chosen, targets) = match chosen {
            Ok(chosen) => chosen,
            Err(why) if self.json || self.reader == Reader::Once => {
                return code(render::unanswered(&why, &suite.loaded, "test", self.json));
            }
            Err(why) => return Some(Ended { green: false, says: format!("error: {why}"), body: String::new() }),
        };
        // The warnings of the lint; whoever waits for the first mistake gets them after it.
        let mut warned = 0;
        if !self.json && self.reader == Reader::Once {
            tell(&stages_of(&suite));
            warned = suite.warnings.len();
        }
        let outcome = self.outcome(&project, &mut suite, &chosen, &targets, stops)?;
        let green = suite.green(&outcome.tested) && outcome.on.as_ref().is_none_or(|(_, on)| test::agree(on));
        let ended = if self.json {
            render::reply(outcome.reply(&suite));
            Ended { green, says: String::new(), body: String::new() }
        } else {
            self.tell(&suite, &chosen, &outcome, warned, green)
        };
        if self.reader == Reader::Once {
            // The process ends here, and takes the program with it as a whole.
            std::mem::forget(suite);
        }
        Some(ended)
    }

    /// The answer for a program with errors.
    fn stopped(&self, stopped: &Stopped) -> Ended {
        let errors = render::diags(stopped.errors(), stopped.sources());
        match self.reader {
            _ if self.json => render::reply(stopped.reply("test")),
            Reader::Once => {
                tell(&stages_to(stopped));
                render::more(stopped.errors());
            }
            Reader::Log => tell(&errors),
            Reader::Screen => {}
        }
        Ended { green: false, says: render::count(stopped.errors().len(), "error"), body: errors }
    }

    /// Run the checks, say each when it ends, and find what else is asked for. `None`: `stops` has ended it.
    fn outcome(
        &self,
        project: &Project,
        suite: &mut Suite,
        chosen: &[Check],
        targets: &[DeclRef],
        stops: Stops<'_>,
    ) -> Option<Outcome> {
        let list = Listing::of(&suite.loaded.program.prog, chosen).keeping_guesses(self.mends);
        let list = Mutex::new((list, Vec::new()));
        let prog = &suite.loaded.program.prog;
        let say_broke = |check: Check, broke: &Broke| {
            if self.stream {
                emit(&format!("{}\n", Json::from(test::broke(&check.name(prog), check.kind(), broke))));
            } else if !self.json {
                tell(&Listing::broke(&check.name(prog), broke));
            }
        };
        let say = |c: &CheckResult| {
            let sources = &prog.sources;
            if self.stream {
                emit(&format!("{}\n", Json::from(test::ended(c, sources))));
            } else if !self.json && (self.reader == Reader::Once || c.status != Status::Pass) {
                let (list, said) = &mut *list.lock().unwrap_or_else(PoisonError::into_inner);
                said.push(c.name.clone());
                tell(&list.line(c, sources));
            }
        };
        let (mut tested, coverage) = match &self.seeds {
            _ if self.coverage => {
                let (tested, coverage) = suite.run_watched(chosen, self.config);
                (tested, Some(coverage))
            }
            Some(seeds) => (suite.run_seeds(chosen, self.config, seeds.clone(), &self.store, self.fail_fast), None),
            None => {
                let hears = |check: Check, heard: Heard<&CheckResult>| match heard {
                    Heard::Broke(broke) => say_broke(check, &broke),
                    Heard::Ended(result) => say(result),
                };
                let follow = Follow { hears: &hears, stops, fail_fast: self.fail_fast };
                (suite.run_heard(chosen, self.config, &self.store, follow), None)
            }
        };
        if tested.stopped || stops() {
            return None;
        }
        // Which seed or which run is the last is known at the end.
        if self.coverage || self.seeds.is_some() {
            tested.report.checks.iter().for_each(say);
        }
        let (list, said) = list.into_inner().unwrap_or_else(PoisonError::into_inner);
        suite.explain(project, &mut tested, self.config, &self.store, self.mends.then_some(stops));
        if stops() {
            return None;
        }
        let mends = list.since(&tested.report.checks, &suite.loaded.program.prog.sources);
        let on = self.on.map(|target| (target, test::on(project, suite, &tested, target)));
        // Where a check is red without a change, red says nothing of one.
        let mutants = (self.mutate && tested.report.green())
            .then(|| test::mutants(project, &suite.loaded, targets, self.config, &self.store));
        Some(Outcome { tested, said, mends, coverage, on, mutants })
    }

    /// Say as text what was not said while the checks ran. The first `warned` warnings were.
    fn tell(&self, suite: &Suite, chosen: &[Check], outcome: &Outcome, warned: usize, green: bool) -> Ended {
        let Outcome { tested, said, mends, coverage, on, mutants } = outcome;
        let prog = &suite.loaded.program.prog;
        let warnings = render::diags(&suite.warnings[warned..], &prog.sources);
        let parity = on.as_ref().map(|(target, on)| parity(suite, *target, on)).unwrap_or_default();
        let mut looked = coverage.as_ref().map(|c| render::coverage(c, prog)).unwrap_or_default();
        looked += &mutants.as_ref().map(render::mutants).unwrap_or_default();
        let mends = if mends.is_empty() { String::new() } else { format!("mends\n{mends}") };
        let whole = suite.not_chosen(tested) == 0 && tested.left == 0;
        if !green {
            self.store.is_red(prog);
        }
        // Told once: whoever asks for it knows it.
        let asks = if green && whole && self.store.turns_green(prog) && !self.mutate { NEXT } else { "" };
        let mut ended = Ended { green, says: tested.report.summary(), body: String::new() };
        if tested.left > 0 {
            ended.says += &format!(", {} not run", tested.left);
        }
        if !suite.warnings.is_empty() {
            ended.says += &format!(", {}", render::count(suite.warnings.len(), "warning"));
        }
        let denied = suite.denied();
        if let Some(denied) = &denied {
            ended.says += &format!("; {denied}");
        }
        match self.reader {
            Reader::Once => {
                tell(&mends);
                self.show(suite, tested);
                tell(&(warnings + &parity));
                emit(&(looked + asks));
                // Last: who reads the end alone takes `0 failed` for green.
                tell(&denied.map(|denied| format!("{denied}\n")).unwrap_or_default());
            }
            Reader::Log => {
                tell(&(mends + &render::trouble(&tested.cache) + &warnings + &parity));
                emit(&(looked + asks));
            }
            Reader::Screen => {
                // As they were said, so that none moves, each now with what mends it.
                let mut list = Listing::of(prog, chosen);
                let named = |name: &String| tested.report.checks.iter().find(|c| c.name == *name);
                ended.body = said.iter().filter_map(named).map(|c| list.line(c, &prog.sources)).collect();
                ended.body += &(render::trouble(&tested.cache) + &warnings + &parity + &looked + asks);
            }
        }
        ended
    }

    /// How the checks ended, after their lines.
    fn show(&self, suite: &Suite, tested: &Tested) {
        let status = match tested.report.green() {
            false => "failure",
            true if suite.denied().is_some() => "error",
            true => "ok",
        };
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
        let laws = [suite.without_a_law(tested), suite.seldom_accepted(tested)].into_iter().flatten();
        for line in laws.chain(suite.one_answer(tested)) {
            emit(&format!("{line}\n"));
        }
    }
}

impl Outcome {
    fn reply(&self, suite: &Suite) -> Reply {
        let prog = &suite.loaded.program.prog;
        let mut reply = suite.reply(&self.tested);
        if let Some((target, on)) = &self.on {
            reply = test::with_parity(reply, *target, on, &prog.sources);
        }
        if let Some(coverage) = &self.coverage {
            reply = test::with_coverage(reply, coverage, prog);
        }
        if let Some(mutants) = &self.mutants {
            reply = mutants.tell(reply);
        }
        reply
    }
}

/// `run 3 (shop.slg)`: which run it is, and what changed since the one before.
fn title(number: u32, changed: &[String]) -> String {
    match changed {
        [] => format!("run {number}"),
        [a, b, c, more @ ..] if !more.is_empty() => format!("run {number} ({a}, {b}, {c} and {} more)", more.len()),
        few => format!("run {number} ({})", few.join(", ")),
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
        shown(dir)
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
    let own = render::own_libraries(&stand_ins(stopped.sources()));
    parsed + &failed + &render::indented(&render::diags(stopped.errors(), stopped.sources())) + &own
}

/// The stages before the tests.
fn stages_of(suite: &Suite) -> String {
    let linted = match &suite.warnings[..] {
        [] => "ok",
        _ if suite.denied().is_some() => "error",
        _ => "warning",
    };
    let not_read: Vec<String> = suite.loaded.not_read.iter().map(|dir| format!("{}/", shown(dir))).collect();
    let not_read = if not_read.is_empty() { String::new() } else { format!("; not read: {}", not_read.join(", ")) };
    [
        render::stage("parse", "ok", &(render::count(suite.loaded.files(), "file") + &not_read)),
        render::own_libraries(&stand_ins(&suite.loaded.program.prog.sources)),
        render::stage("check", "ok", "names, types, notes, effects"),
        render::stage("lint", linted, &render::count(suite.warnings.len(), "warning")),
        render::indented(&render::diags(&suite.warnings, &suite.loaded.program.prog.sources)),
    ]
    .concat()
}
