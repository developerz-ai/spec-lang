//! Writing the answers of the verbs: as a person reads them, or one JSON object on one line.

use crate::{colour, screen};
use spec_lang_cache::{State, Tested};
use spec_lang_diag::Diag;
use spec_lang_ir::{Program, StandIn, stand_ins};
use spec_lang_syntax::SourceMap;
use spec_lang_testing::{Coverage, What as Way, on_one_line};
use spec_lang_verbs::build::{CHECKS, Output, What, named};
use spec_lang_verbs::doctor::APPS_RUN;
use spec_lang_verbs::explain::Page;
use spec_lang_verbs::run::Did;
use spec_lang_verbs::test::{Fates, Mutants, Unnoticed};
use spec_lang_verbs::view::{Card, Listed};
use spec_lang_verbs::{Loaded, Reply, Stopped};
use spec_lang_wire::{shown, typed};
use std::borrow::Borrow;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the reader of standard output went away.
static GONE: AtomicBool = AtomicBool::new(false);

/// Say `s` on standard output, on the [`screen`] where there is one.
pub fn emit(s: &str) {
    if !screen::add(s) {
        write(s);
    }
}

/// Write to standard output; a reader that went away (`| head`) is not an error.
pub fn write(s: &str) {
    let mut out = std::io::stdout().lock();
    if out.write_all(s.as_bytes()).and_then(|()| out.flush()).is_err() {
        GONE.store(true, Ordering::Relaxed);
    }
}

/// [`emit`] a report, in colours on a terminal.
pub fn tell(s: &str) {
    emit(&colour::on(&std::io::stdout(), s));
}

/// Say on standard error what went wrong, in colours on a terminal; on the [`screen`] where there is one.
pub fn complain(s: &str) {
    let s = colour::on(&std::io::stderr(), s);
    if !screen::add(&s) {
        eprint!("{s}");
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
        complain(&diags(stopped.errors(), stopped.sources()));
        complain(&own_libraries(&stand_ins(stopped.sources())));
        more(stopped.errors());
    }
    1
}

/// Tell a person at a terminal which command says more of an error.
pub fn more(errors: &[Diag]) {
    if let Some(first) = errors.first().filter(|_| std::io::stdout().is_terminal()) {
        tell(&format!("  = more: spec-lang explain {}\n", first.code));
    }
}

/// Say why the program has no answer for `verb`, and give the exit code.
pub fn unanswered(why: &str, loaded: &Loaded<impl Borrow<Program>>, verb: &'static str, json: bool) -> u8 {
    if json {
        reply(Reply::unanswered(loaded, verb, why));
    } else {
        complain(&format!("error: {why}\n"));
    }
    1
}

/// A line for each library that was taken for the one of the toolchain.
pub fn own_libraries(all: &[StandIn]) -> String {
    all.iter().map(|l| format!("`{}` comes from {}, not from this toolchain\n", l.name, l.from)).collect()
}

/// `1 file`, `2 files`.
pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// `check   ok       ...`: how a stage of `test` ended.
pub fn stage(stage: &str, status: &str, detail: &str) -> String {
    format!("{stage:<7} {status:<8} {detail}\n")
}

pub fn diags(diags: &[Diag], sources: &SourceMap) -> String {
    diags.iter().map(|d| d.human(sources)).collect()
}

pub fn indented(text: &str) -> String {
    text.lines().map(|l| if l.is_empty() { "\n".to_string() } else { format!("  {l}\n") }).collect()
}

/// The counts of a run, what the program assumes or only states, and what was not run or went wrong with the cache.
pub fn counts(t: &Tested, p: &Program) -> String {
    let mut out = format!("{}\n", t.report.summary());
    if t.left > 0 {
        let were = if t.left == 1 { "1 check was".to_string() } else { format!("{} checks were", t.left) };
        out += &format!(
            "{were} not run, and nothing is known of what they say: --fail-fast ends at the first that fails\n"
        );
    }
    out += &p.assumed().map(|(decl, reason)| format!("assumed of {decl}: {reason}\n")).collect::<String>();
    out += &p
        .stated()
        .map(|(decl, limit)| format!("stated of {decl}, measured by nothing here: {limit}\n"))
        .collect::<String>();
    if t.cost.cached > 0 {
        out += &format!("{} run; {} unchanged since passing\n", t.cost.ran, t.cost.cached);
    }
    match t.report.checks.iter().filter(|c| c.earlier).count() {
        0 => {}
        n => {
            out += &format!(
                "{n} failed on what an earlier run found, not on a draw of this one (--no-cache draws alone)\n"
            )
        }
    }
    out + &trouble(&t.cache)
}

/// Why results could not be kept, or read.
pub fn trouble(State { homeless, trouble }: &State) -> String {
    let mut out = homeless.iter().map(|why| format!("no result is kept: {why}\n")).collect::<String>();
    if trouble.damaged > 0 {
        out += &format!("{} damaged results are gone\n", trouble.damaged);
    }
    out + &trouble.unwritten.iter().map(|why| format!("no result is kept: {why}\n")).collect::<String>()
}

/// What no check notices, each with the checks that saw it.
pub fn mutants(m: &Mutants) -> String {
    let count = |f: &Fates, of: &str, none: &str| {
        let noticed: usize = f.noticed.values().sum();
        let undecided = match f.undecided.values().sum::<usize>() {
            0 => String::new(),
            n => format!(", {n} not decided"),
        };
        let (tried, refused, unnoticed) = (f.tried(), f.refused, f.unnoticed.len());
        let ran_out = f.undecided.iter().map(|(check, n)| format!("  not decided, {check} took too many steps: {n}\n"));
        let line = format!("{tried} {of}: {noticed} noticed, {refused} no program{undecided}, {unnoticed} {none}\n");
        line + &ran_out.collect::<String>()
    };
    let mut out = count(&m.changes, "changes of a fn, rule or flow", "that no check notices");
    out += &m.changes.unnoticed.iter().map(unnoticed).collect::<String>();
    out += &count(&m.denials, "expectations turned to their opposite", "that pass as well");
    out + &m.denials.unnoticed.iter().map(unnoticed).collect::<String>()
}

/// What nobody exercised, a line each.
pub fn coverage(c: &Coverage, p: &Program) -> String {
    let mut out = match c.uncovered.len() {
        0 => "every body was run, and every choice went each way\n".to_string(),
        n => format!("{n} ways no check went\n"),
    };
    for u in &c.uncovered {
        let text = if u.what == Way::Body { String::new() } else { format!(" `{}`", line(p.snippet(u.at))) };
        let near = u.nearest.map(|n| format!(", the nearest was {n} away")).unwrap_or_default();
        let decl = p.qualified(p.info(u.decl));
        out += &format!("  {}  {decl}  {}{text}: never {}{near}\n", p.location(u.at), u.what.as_str(), u.missing);
    }
    if !c.derived_only.is_empty() {
        out += &format!("refused only in generated runs, by no example: {}\n", c.derived_only.join(", "));
    }
    out
}

/// A piece of source on one line.
fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unnoticed(u: &Unnoticed) -> String {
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

/// What each statement of a `run` answered, and below it the sentence of a refusal, or what it changed.
pub fn did(all: &[Did]) -> String {
    let mut out = String::new();
    for d in all {
        let answer = d.answer.as_ref().map(|a| format!(" -> {a}")).unwrap_or_default();
        out += &format!("{}{answer}\n", d.text);
        d.why.iter().for_each(|why| out += &format!("  {}\n", on_one_line(why)));
        d.changed.iter().for_each(|entry| out += &format!("  {entry}\n"));
    }
    out
}

/// What `explain` says of one thing.
pub fn page(p: &Page) -> String {
    let between = if p.says.contains('\n') { "\n\n" } else { ": " };
    let mut out = format!("{}{between}{}\n", p.topic, p.says.trim_end());
    for shown in &p.programs {
        out += &format!("\n{}:\n\n{}", shown.title, indented(&shown.source));
        if let Some(answer) = &shown.answer {
            out += &format!("\n{}", indented(answer));
        }
    }
    if !p.also.is_empty() {
        out += &format!("\ngets it too:\n\n{}", p.also.iter().map(|part| format!("  - {part}\n")).collect::<String>());
    }
    if !p.more.is_empty() {
        out += &format!("\n{}\n", p.more.join("\n"));
    }
    out
}

/// What there is, a line each, by module.
pub fn listing(all: &[Listed]) -> String {
    let mut out = String::new();
    let mut module = None;
    for d in all {
        if module != Some(&d.module) {
            module = Some(&d.module);
            out += &format!("{}\n", d.module);
        }
        let is_pub = if d.is_pub { "pub " } else { "" };
        let line = format!("  {:<9} {:<40}  {}", format!("{is_pub}{}", d.kind), d.form, d.why.as_deref().unwrap_or(""));
        out += &format!("{}\n", line.trim_end());
    }
    out
}

pub fn output(o: &Output) -> String {
    let dir = shown(&o.dir);
    match &o.what {
        What::App(name) => {
            let on = if APPS_RUN { "start it" } else { "it does not run on Windows; on Linux or macOS" };
            let [build, check] = ["bin/build", CHECKS].map(|file| typed(o.dir.join(file)));
            let app = o.starts.as_ref().map(|file| typed(o.dir.join(file)));
            let start = app.as_ref().map(|app| format!("{on}: {build} && {app}\n"));
            let serve = app.zip(o.manual.serves.as_ref()).filter(|_| APPS_RUN);
            let serve = serve.map(|(app, word)| format!("serve it: {app} {word}\n"));
            let check = format!("check it: {check}\n");
            let forgets = o.manual.forgets.as_ref().map(|f| {
                format!("forgets when it ends: {}; `{}` on the app keeps it\n", f.states.join(", "), f.kept_by)
            });
            let idle = (!o.manual.idle.is_empty()).then(|| {
                let (timer, it) = if o.manual.idle.len() == 1 { ("timer", "it") } else { ("timers", "them") };
                let names = named(o.manual.idle.iter().map(String::as_str));
                format!("not in this app: the {timer} {names}; name {it} under `rules:` to have {it} run\n")
            });
            let unheard = (!o.manual.unheard.is_empty()).then(|| {
                let names = named(o.manual.unheard.iter().map(String::as_str));
                format!("nobody sees the reply of {names}: a command shows what its rule says by `out.line(..)`\n")
            });
            let lines = [start, serve, Some(check), forgets, idle, unheard].into_iter().flatten().collect::<String>();
            format!("{name}  {} -> {dir}\n{lines}", o.written)
        }
        What::Tests(target) => {
            format!("checks, {target}  {} -> {dir}\nrun them: {}\n", o.written, typed(o.dir.join("bin/test")))
        }
    }
}
