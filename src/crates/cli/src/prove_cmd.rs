//! `spec-lang prove`: what holds in every run, what a run breaks, and what is not known.

use crate::args::Args;
use crate::render::{self, count, emit};
use spec_lang_syntax::SourceMap;
use spec_lang_verbs::prove::{self, Counter, Kept, Level, Options, Proved, Report, Ruling};
use spec_lang_verbs::{Overlay, Project};

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (json, check) = (args.has("--json"), args.has("--check"));
    let config = args.config()?;
    let defaults = Options::default();
    let options = Options {
        steps: args.tries("--budget", defaults.steps)?,
        runs: config.runs,
        seed: config.seed,
        jobs: config.jobs,
    };
    let (project, named) = args.project_and_names()?;
    if check && !named.is_empty() {
        return Err("--check compares the evidence of the whole program: it takes no declaration".into());
    }
    let opened = Project::open(&project);
    let (project, loaded) = match opened.and_then(|p| p.check(&Overlay::new()).map(|loaded| (p, loaded))) {
        Ok(both) => both,
        Err(stopped) => return Ok(render::stopped(&stopped, "prove", json)),
    };
    let mut proved = match prove::prove(&loaded, named, options) {
        Ok(proved) => proved,
        Err(why) => return Ok(render::unanswered(&why, &loaded, "prove", json)),
    };
    let mut kept = None;
    if let Some(ledger) = &proved.ledger {
        let done = if check {
            prove::compare(&project, ledger).map(|()| None)
        } else {
            prove::keep(&project, ledger).map(Some)
        };
        match done {
            Ok(k) => kept = k,
            Err(d) => proved.errors.push(d),
        }
    }
    let sources = &loaded.program.prog.sources;
    if json {
        render::reply(proved.reply(&loaded, kept));
    } else {
        emit(&told(&proved, sources, args.has("--all")));
        render::complain(&render::diags(&proved.errors, sources));
        emit(&ending(&proved, kept));
    }
    Ok(u8::from(!proved.errors.is_empty()))
}

/// Each declaration that claims something, what is not proven of it, and with `all` what is.
fn told(proved: &Proved, sources: &SourceMap, all: bool) -> String {
    let mut out = String::new();
    for r in proved.reports.iter().filter(|r| !r.claims.is_empty() || !r.not_seen.is_empty()) {
        let counts = ["proven", "refuted", "unknown"].map(|l| (r.count(l), l));
        let counts: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, l)| format!("{n} {l}")).collect();
        let counts = if counts.is_empty() { "nothing claimed".to_string() } else { counts.join(", ") };
        out += &format!("{}  {counts}  {:.1?}\n", r.name, r.took);
        for c in r.claims.iter().filter(|c| all || !matches!(c.level, Level::Proven { .. })) {
            out += &claim(r, c, sources);
        }
        for n in &r.not_seen {
            let at = n.span.map(|s| format!("  {}", sources.location(s))).unwrap_or_default();
            out += &format!("  not looked into: {}{at}\n", n.what);
        }
    }
    out
}

fn claim(r: &Report, c: &Ruling, sources: &SourceMap) -> String {
    let name = c.key.strip_prefix(&format!("{}#", r.name)).unwrap_or(&c.key);
    let head = format!("  {:<8} {:<7} {name}  {}\n", c.level.as_str(), c.kind.as_str(), sources.location(c.span));
    let broken = |k: &Counter| {
        let world: String = k.world.iter().map(|(state, value)| format!(" with {state} = {value}")).collect();
        format!("           {}{world}: {}\n", k.call, k.says)
    };
    match &c.level {
        Level::Proven { never, .. } => {
            let tried =
                if *never { "no run comes here".into() } else { count(c.reached as usize, "run") + " came here" };
            format!("{head}           {tried}; trusts {}\n", trusts())
        }
        Level::Refuted(k) => format!("{head}{}           {}\n", broken(k), r.who(k)),
        Level::Unknown { why, counter } => {
            let tried = match (counter, c.reached) {
                (Some(k), _) => broken(k),
                (None, 0) => "           no drawn run came here\n".to_string(),
                (None, n) => format!("           held on the {} that came here\n", count(n as usize, "run")),
            };
            format!("{head}           {why}\n{tried}")
        }
    }
}

fn trusts() -> String {
    format!("kernel@{} (assumed), encode@{} (sampled)", prove::KERNEL, prove::ENCODE)
}

fn ending(proved: &Proved, kept: Option<Kept>) -> String {
    let claims: usize = proved.reports.iter().map(|r| r.claims.len()).sum();
    let not_seen: usize = proved.reports.iter().map(|r| r.not_seen.len()).sum();
    let [proven, refuted, unknown] = ["proven", "refuted", "unknown"].map(|l| proved.count(l));
    let mut out = format!(
        "{}: {proven} proven, {refuted} refuted, {unknown} unknown; {} not looked into\n\
         proven trusts {}, and speaks of the meaning only, of no backend\n",
        count(claims, "claim"),
        count(not_seen, "piece"),
        trusts(),
    );
    match kept {
        Some(Kept::Written) => out += "ledger: spec-lang.ledger written\n",
        Some(Kept::Unchanged) => out += "ledger: spec-lang.ledger unchanged\n",
        None => {}
    }
    out
}
