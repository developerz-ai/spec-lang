//! Writing the answers of the verbs: as a person reads them, or one JSON object on one line.

use spec_lang_cache::{State, Tested};
use spec_lang_diag::Diag;
use spec_lang_ir::Program;
use spec_lang_syntax::SourceMap;
use spec_lang_verbs::build::{Output, What};
use spec_lang_verbs::test::{Fates, Mutants, Unnoticed};
use spec_lang_verbs::view::Card;
use spec_lang_verbs::{Loaded, Reply, Stopped};
use std::borrow::Borrow;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the reader of standard output went away.
static GONE: AtomicBool = AtomicBool::new(false);

/// Write to standard output; a reader that went away (`| head`) is not an error.
pub fn emit(s: &str) {
    let mut out = std::io::stdout().lock();
    if out.write_all(s.as_bytes()).and_then(|()| out.flush()).is_err() {
        GONE.store(true, Ordering::Relaxed);
    }
}

/// Whether to stop talking.
pub fn nobody_reads() -> bool {
    GONE.load(Ordering::Relaxed)
}

pub fn reply(reply: Reply) {
    emit(&format!("{}\n", reply.json()));
}

/// Say what is wrong with a program `verb` cannot go on with, and give the exit code.
pub fn stopped(stopped: &Stopped, verb: &'static str, json: bool) -> u8 {
    if json {
        reply(stopped.reply(verb));
    } else {
        eprint!("{}", diags(stopped.errors(), stopped.sources()));
    }
    1
}

/// Say why the program has no answer for `verb`, and give the exit code.
pub fn unanswered(why: &str, loaded: &Loaded<impl Borrow<Program>>, verb: &'static str, json: bool) -> u8 {
    if json {
        reply(Reply::unanswered(loaded, verb, why));
    } else {
        eprintln!("error: {why}");
    }
    1
}

/// `check   ok       ...`: how a stage of `test` ended.
pub fn stage(stage: &str, status: &str, detail: &str) -> String {
    format!("{stage:<7} {status:<8} {detail}\n")
}

pub fn diags(diags: &[Diag], sources: &SourceMap) -> String {
    diags.iter().map(|d| d.human(sources)).collect()
}

pub fn indented(text: &str) -> String {
    text.lines().map(|l| format!("  {l}\n")).collect()
}

/// The checks, the counts, and what was not run or went wrong with the cache.
pub fn report(t: &Tested, sources: &SourceMap) -> String {
    let mut out = format!("{}{}\n", t.report.human(sources), t.report.summary());
    if t.cost.cached > 0 {
        out += &format!("{} run; {} unchanged since they passed\n", t.cost.ran, t.cost.cached);
    }
    let State { homeless, trouble } = &t.cache;
    if let Some(why) = homeless {
        out += &format!("no result is kept: {why}\n");
    }
    if trouble.damaged > 0 {
        out += &format!("{} damaged results are gone\n", trouble.damaged);
    }
    out + &trouble.unwritten.iter().map(|why| format!("no result is kept: {why}\n")).collect::<String>()
}

/// What no check notices, each with the checks that saw it.
pub fn mutants(m: &Mutants) -> String {
    let count = |f: &Fates, of: &str, none: &str| {
        let noticed: usize = f.noticed.values().sum();
        format!("{} {of}: {noticed} noticed, {} no program, {} {none}\n", f.tried(), f.refused, f.unnoticed.len())
    };
    let mut out = count(&m.changes, "changes of a fn or rule", "that no check notices");
    out += &m.changes.unnoticed.iter().map(unnoticed).collect::<String>();
    out += &count(&m.denials, "expectations turned to their opposite", "that pass as well");
    out + &m.denials.unnoticed.iter().map(unnoticed).collect::<String>()
}

fn unnoticed(u: &Unnoticed) -> String {
    let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let is = if u.is.is_empty() { "nothing".into() } else { format!("`{}`", line(&u.is)) };
    let seen = match &u.seen_by[..] {
        [] => "no run saw a difference".to_string(),
        by => {
            let more = by.len().saturating_sub(3);
            let more = if more == 0 { String::new() } else { format!(" and {more} more") };
            format!("these saw a difference and pass: {}{more}", by[..by.len().min(3)].join(", "))
        }
    };
    format!("  {}  {}  {}: `{}` as {is}\n      {seen}\n", u.at, u.decl, u.op, line(&u.was))
}

pub fn card(c: &Card) -> String {
    let list = |names: &[String]| if names.is_empty() { "-".into() } else { names.join(", ") };
    let mut out = format!("{}  {}{}  {}  {}\n", c.decl, c.kind, if c.is_pub { ", pub" } else { "" }, c.at, c.handle);
    if let Some(why) = &c.why {
        out += &format!("why: {why}\n");
    }
    out += &format!("\n{}\n\n", c.source);
    if let Some(foreign) = &c.foreign {
        out += &format!("foreign:  {foreign}: the interpreter blocks a check that reaches it\n");
    }
    out += &format!("names:    {}\nnamed by: {}\n", list(&c.names), list(&c.named_by));
    out += &format!("checks:   {} of {} reach it; `spec-lang test` runs them\n", c.checks.len(), c.of);
    for check in &c.checks {
        let line = format!("  {:<8} {}  {}", check.kind.as_str(), check.name, check.row.as_deref().unwrap_or(""));
        out += &format!("{}\n", line.trim_end());
    }
    out
}

pub fn output(o: &Output) -> String {
    let what = match &o.what {
        What::App(name) => name.clone(),
        What::Tests(target) => format!("checks, {target}"),
    };
    format!("{what}  {} -> {}\n", o.written, o.dir.display())
}
