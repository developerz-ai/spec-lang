//! `spec-lang prove`: what holds in every run, what a run breaks, and what is not known.

use crate::args::Args;
use crate::render::{self, count, emit};
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_testing::Config;
use spec_lang_verbs::prove::{
    self, Beside, Branches, Counter, Kept, Lack, LawReport, Level, NotSeen, Open, Options, Proved, Report, Ruling,
    Side, Standing, Where,
};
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
        stops: args.has("--self-check"),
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
            prove::keep(&project, &proved, ledger).map(Some)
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
        emit(&heading(&proved, &config));
        emit(&told(&proved, sources, args.has("--all")));
        render::complain(&render::diags(&proved.errors, sources));
        emit(&ending(&proved, kept.as_ref()));
    }
    Ok(u8::from(!proved.errors.is_empty()))
}

/// What there is to have of it: how much holds for every input, and how much only a search tried.
fn heading(proved: &Proved, tests: &Config) -> String {
    let counts = |all: &[(usize, &str)]| -> String {
        let shown = all.iter().filter(|(n, _)| *n > 0);
        shown.map(|(n, what)| format!("; {n} {what}")).collect()
    };
    let mut out = String::new();
    if !proved.reports.is_empty() || proved.laws.is_empty() {
        let claims: usize = proved.reports.iter().map(|r| r.claims.len()).sum();
        let not_seen = proved.reports.iter().map(|r| r.open().count()).sum::<usize>() + proved.not_seen.len();
        let [proven, refuted, unknown] = ["proven", "refuted", "unknown"].map(|l| proved.count(l));
        out += &format!("{}: {proven} proven", count(claims, "claim"));
        if proven > 0 {
            let runs: usize = proved.reports.iter().map(|r| r.audit.runs as usize).sum();
            out += &format!(", which {} for every input, and {} broke none", hold(proven), count(runs, "drawn run"));
        }
        out += &counts(&[(refuted, "refuted, each by a run below"), (unknown, "unknown")]);
        out += &format!("; {} not looked into\n", count(not_seen, "piece"));
    }
    if proved.laws.is_empty() {
        return out;
    }
    let of = |l: &str| proved.laws.iter().filter(|r| r.standing.as_str() == l && !is_aside(r)).count();
    let aside = proved.laws.iter().filter(|l| is_aside(l)).count();
    out += &format!("{}: {} proven", count(proved.laws.len(), "law"), of("proven"));
    if of("proven") > 0 {
        out += &format!(", which {} in every trace", hold(of("proven")));
    }
    out += &counts(&[
        (of("refuted"), "refuted, each by a run below"),
        (of("bounded"), "bounded, which hold in every trace of a small world up to a length"),
        (of("unknown"), "unknown"),
        (
            aside,
            &format!("only searched, by `spec-lang test`, in {} traces of up to {} calls", tests.traces, tests.steps),
        ),
    ]);
    out + "\n"
}

fn hold(n: usize) -> &'static str {
    if n == 1 { "holds" } else { "hold" }
}

/// Whether no run was made of the law here, and nothing is known of it.
fn is_aside(l: &LawReport) -> bool {
    !l.looked && !l.searched && matches!(l.standing, Standing::Unknown { .. })
}

/// Each declaration that claims something, what is not proven of it, and with `all` what is.
fn told(proved: &Proved, sources: &SourceMap, all: bool) -> String {
    let mut out = String::new();
    for r in proved.reports.iter().filter(|r| !r.claims.is_empty() || r.open().next().is_some()) {
        let counts = ["proven", "refuted", "unknown"].map(|l| (r.count(l), l));
        let counts: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, l)| format!("{n} {l}")).collect();
        let mut counts = if counts.is_empty() { "nothing claimed".to_string() } else { counts.join(", ") };
        match r.claims.iter().filter(|c| c.untested().next().is_some()).count() {
            0 => {}
            n => counts += &format!(", {n} untested"),
        }
        out += &format!("{}  {counts}  {:.1?}\n", r.name, r.took);
        // What a proof rests on in the declaration itself is listed there anyway.
        let own = |claim: &str| claim.strip_prefix(&r.name).is_some_and(|rest| rest.starts_with(['#', '?']));
        let is_told = |c: &&Ruling| {
            all || c.denied || !matches!(c.level, Level::Proven { .. }) || c.rests.iter().any(|rest| !own(&rest.claim))
        };
        for c in r.claims.iter().filter(is_told) {
            out += &claim(r, c, sources);
        }
        if all {
            out += &missed(&r.audit.branches, sources);
        }
        for n in r.open() {
            out += &format!("  not looked into: {}\n", piece(n, sources));
        }
    }
    for (_, n) in &proved.not_seen {
        out += &format!("not looked into: {}\n", piece(n, sources));
    }
    let is_told = |l: &&LawReport| all || !matches!(l.standing, Standing::Proven { .. }) || !l.beside.is_empty();
    let laws = proved.laws.iter().filter(|l| !is_aside(l)).filter(is_told);
    for l in laws {
        out += &law(l, sources);
        if all {
            out += &missed(&l.branches, sources);
        }
    }
    out + &aside(&proved.laws, sources)
}

/// The laws that were not run here: those with one reason together, and that once.
fn aside(laws: &[LawReport], sources: &SourceMap) -> String {
    let mut by_reason: Vec<(&Lack, Vec<&LawReport>)> = Vec::new();
    for l in laws.iter().filter(|l| is_aside(l)) {
        let Standing::Unknown { lack, .. } = &l.standing else { continue };
        match by_reason.iter_mut().find(|(other, _)| *other == lack) {
            Some((_, all)) => all.push(l),
            None => by_reason.push((lack, vec![l])),
        }
    }
    let mut out = String::new();
    for (lack, all) in by_reason {
        for l in &all {
            out += &format!("law {}  unknown  {}\n", l.name, sources.location(l.span));
        }
        let them = if all.len() == 1 { "it" } else { "them" };
        out += &lacks("", lack, &[]);
        out += &format!("  no run of {them} was made here: `spec-lang test` searches {them}\n");
    }
    out
}

/// Why there is no proof, where something is open, and what helps.
fn lacks(before: &str, lack: &Lack, all: &[Open]) -> String {
    let helps = if lack.helps.is_empty() { String::new() } else { format!("  {}\n", lack.helps) };
    format!("  {before}{}\n{}{helps}", lack.why, open(all))
}

fn piece(n: &NotSeen, sources: &SourceMap) -> String {
    let at = n.span.map(|s| format!("  {}", sources.location(s))).unwrap_or_default();
    format!("{}{at}", n.says())
}

fn law(l: &LawReport, sources: &SourceMap) -> String {
    let level = match &l.standing {
        Standing::Bounded { bound, .. } => bound.to_string(),
        other => other.as_str().to_string(),
    };
    let mut out = format!("law {}  {level}  {}\n", l.name, sources.location(l.span));
    let of_rules = || if l.rules.is_empty() { String::new() } else { format!(" of {}", l.rules.join(", ")) };
    let held = format!("held on {}", count(l.held as usize, "run"));
    match &l.standing {
        Standing::Proven { by, leans, .. } => {
            let leans = if leans.is_empty() { String::new() } else { format!("; leans on {}", leans.join(", ")) };
            out += &format!("  by {}{}{leans}\n  {held}; trusts {}\n", by.as_str(), of_rules(), trusts());
            out += &untested(&mut l.untested(), sources, "  ");
        }
        Standing::Refuted(b) => {
            let with: String = b.with.iter().chain(&b.world).map(|(k, v)| format!(" with {k} = {v}")).collect();
            out += &format!("  it {}{with}\n  {}\n", b.says(), b.start());
        }
        Standing::Bounded { bound, lack, open: all } => {
            out += "  every trace of so many calls was run from every start\n";
            if bound.closed && bound.steps > 0 {
                out += "  a longer one comes to no other world\n";
            }
            out += &lacks("not proven: ", lack, all);
        }
        Standing::Unknown { lack, open: all } => {
            out += &lacks("", lack, all);
            out += &match (l.held, all.is_empty()) {
                (1.., _) => format!("  {held}\n"),
                (0, false) => "  no drawn run came to where it may break: `--runs <n>` draws more\n".to_string(),
                (0, true) => String::new(),
            };
        }
    }
    if let Some(says) = Beside::says(&l.beside) {
        out += &format!("  {says}\n");
    }
    out
}

/// Where a proof of a law is missing something, and what.
fn open(all: &[Open]) -> String {
    let mut out = String::new();
    for o in all {
        let at = match &o.at {
            Where::Start => "where the program starts",
            Where::World => "any world",
            Where::Step(rule) => rule,
            Where::Values => "any values",
        };
        let ways = if o.ways.is_empty() { String::new() } else { format!(", where {}", o.ways.join(" and ")) };
        out += &format!("  open: {at}{ways}: {}\n", o.why);
        if !o.without.is_empty() {
            out += &format!("    it follows from {}, which is not shown to be kept\n", o.without.join(" and "));
        }
    }
    out
}

fn claim(r: &Report, c: &Ruling, sources: &SourceMap) -> String {
    let name = c.key.strip_prefix(&format!("{}#", r.name)).unwrap_or(&c.key);
    let mut head = format!("  {:<8} {:<7} {name}  {}\n", c.level.as_str(), c.kind.as_str(), sources.location(c.span));
    if c.denied {
        head += "           the row is there; who may not write it is refused (Missing)\n";
    }
    if let Some(over) = &c.over {
        head += &format!("           {over}\n");
    }
    let broken = |k: &Counter| {
        let world: String = k.world.iter().map(|(state, value)| format!(" with {state} = {value}")).collect();
        format!("           {}{world}: {}\n", k.call, k.says)
    };
    match &c.level {
        Level::Proven { never, .. } => {
            let tried =
                if *never { "no run comes here".into() } else { count(c.reached as usize, "run") + " came here" };
            let rests = c.rests.iter().map(|r| format!(", {} ({}: {})", r.claim, r.level, r.why));
            let untested = untested(&mut c.untested(), sources, "           ");
            format!("{head}           {tried}; trusts {}{}\n{untested}", trusts(), rests.collect::<String>())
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

/// Where the code is that says what a proof leans on and no run tested.
fn untested(all: &mut dyn Iterator<Item = Span>, sources: &SourceMap, indent: &str) -> String {
    let all: Vec<String> = all.map(|at| sources.location(at).to_string()).collect();
    if all.is_empty() { String::new() } else { format!("{indent}untested, what is known at {}\n", all.join(", ")) }
}

/// Where no run came, and where nobody can tell: a wrong term there was held against nothing.
fn missed(b: &Branches, sources: &SourceMap) -> String {
    let shown = |(at, side): (Span, Side)| {
        let side = match side {
            Side::Runs => "",
            Side::Fails => " (fails)",
            Side::Passes => " (goes on)",
            Side::Skips => " (skipped)",
        };
        format!("{}{side}", sources.location(at))
    };
    let of = |what: &str, at: Vec<String>| match at.len() {
        0 => String::new(),
        n => format!("  {what} {n} of {}: {}\n", branches(b.count()), at.join(", ")),
    };
    of("no run came to", b.missed().map(shown).collect())
        + &of("nobody can tell whether a run came to", b.untold().map(shown).collect())
}

fn branches(n: usize) -> String {
    if n == 1 { "1 branch".into() } else { format!("{n} branches") }
}

fn trusts() -> String {
    let shown = |t: &String| t.split_once(':').map_or(t.clone(), |(name, level)| format!("{name} ({level})"));
    prove::trusted(false).iter().map(shown).collect::<Vec<_>>().join(", ")
}

fn ending(proved: &Proved, kept: Option<&Kept>) -> String {
    // What several declarations call is one text.
    let mut ways = Branches::default();
    let all = proved.reports.iter().map(|r| &r.audit.branches).chain(proved.laws.iter().map(|l| &l.branches));
    all.for_each(|b| ways.add(b));
    let of_branches = match (ways.count(), ways.missed().count(), ways.untold().count()) {
        (0, _, _) => String::new(),
        (all, 0, 0) => format!("{}: a run came to each\n", branches(all)),
        (all, no, untold) => {
            let of = match (no, untold) {
                (no, 0) => format!("no run came to {no}"),
                (0, untold) => format!("nobody can tell whether a run came to {untold}"),
                (no, untold) => format!("no run came to {no}, and of {untold} nobody can tell"),
            };
            format!("{}: {of}, so what is said of them is held against nothing\n", branches(all))
        }
    };
    let mut out = format!("{of_branches}proven trusts {}, and speaks of the meaning only, of no backend\n", trusts());
    let of_claims = proved.reports.iter().flat_map(|r| &r.claims).filter(|c| c.untested().next().is_some()).count();
    let of_laws = proved.laws.iter().filter(|l| l.untested().next().is_some()).count();
    if of_claims + of_laws > 0 {
        let all = count(of_claims + of_laws, "proof");
        out += &format!("{all} untested: on a fact that no run was held against\n");
    }
    if proved.laws.iter().any(|l| matches!(l.standing, Standing::Proven { .. })) {
        out += "every proof of a law assumes that no call runs out of room: numbers of 128 bits, 64 MiB of text, ten million \
                items\n";
    }
    match kept {
        Some(Kept::Written { lost, unread }) => {
            for l in lost {
                out += &format!("{}\n", l.says());
            }
            if let Some(why) = unread {
                out += &format!("what the ledger said before is not known, for {why}\n");
            }
            out += "ledger: spec-lang.ledger written\n";
        }
        Some(Kept::Unchanged) => out += "ledger: spec-lang.ledger unchanged\n",
        None => {}
    }
    out
}
