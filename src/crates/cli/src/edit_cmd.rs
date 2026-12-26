//! `spec-lang edit`: change a program by the names of what changes, all of a request or nothing.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::Status;
use spec_lang_verbs::edit::{Came, Change, Changes, Edit, Edited, OPS, Request, edit};
use spec_lang_verbs::{Overlay, Project, Reply};
use spec_lang_wire::Json;
use std::collections::BTreeMap;
use std::io::Read;

/// The flags that say what to do to their value, the target.
pub const DO: [&str; 7] = ["--replace", "--add", "--create", "--remove", "--move", "--rename", "--renamed"];
/// The flags that say how, where and to what.
pub const HOW: [&str; 7] = ["--at", "--before", "--after", "--to", "--with", "--base", "--reads"];

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let mut args = args.clone();
    let from_input = args.take("-");
    let config = args.config()?;
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let (project, _) = args.project(0)?;
    let request = if from_input {
        if let Some(flag) = DO.iter().chain(&HOW).find(|f| args.has(f)) {
            return Err(format!("{flag} and `-`: the edits come from flags or from standard input"));
        }
        read_request()?
    } else {
        request(&args)?
    };
    let json = args.has("--json");
    let mut project = match Project::open(&project) {
        Ok(project) => project,
        Err(stopped) => return Ok(render::stopped(&stopped, "edit", json)),
    };
    let edited = edit(&project, &Overlay::new(), &request, config, &store);
    let write = edited.accepted() && !args.has("--dry-run");
    let lost = if write { project.commit(&edited.unwritten).err() } else { None };
    let reply = match &lost {
        Some(why) => Reply::lost("edit", why),
        None => edited.reply(write.into()),
    };
    let ok = reply.ok;
    if json {
        render::reply(reply);
    } else if let Some(why) = lost {
        render::complain(&why.human(&SourceMap::new()));
    } else {
        emit(&human(&edited, write));
        render::complain(&errors(&edited));
    }
    Ok(u8::from(!ok))
}

/// `{"edits": [...]}` from standard input.
fn read_request() -> Result<Request, String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).map_err(|e| format!("standard input: {e}"))?;
    let json = Json::parse(&text).map_err(|e| format!("standard input: {e}"))?;
    Request::read(json.as_obj().ok_or("standard input: not an object")?)
}

/// The one edit that flags say.
fn request(args: &Args<'_>) -> Result<Request, String> {
    let asked: Vec<&str> = DO.into_iter().filter(|f| args.has(f)).collect();
    let [flag] = asked.as_slice() else {
        return Err(format!("say one thing to do: {}; or `-` for a request on standard input", DO.join(", ")));
    };
    let op = flag.trim_start_matches('-');
    let takes = OPS.iter().find(|(name, _)| *name == op).map_or(&[][..], |(_, takes)| takes);
    let given = |flag: &str| args.value(flag).map(str::to_string);
    if let Some(extra) = HOW.iter().find(|f| {
        let key = f.trim_start_matches('-');
        args.has(f) && !["base", "reads"].contains(&key) && !takes.contains(&key)
    }) {
        return Err(format!("{flag} takes no {extra}"));
    }
    let change = Change::of(op, given("--at"), given("--before"), given("--after"), given("--to"), given("--with"))?;
    let read = |pair: &str| match pair.split_once('=') {
        Some((name, handle)) => Ok((name.to_string(), handle.to_string())),
        None => Err(format!("--reads takes name=handle, found {pair:?}")),
    };
    let reads = args.values("--reads").into_iter().map(read).collect::<Result<BTreeMap<_, _>, _>>()?;
    let target = args.value(flag).unwrap_or_default().to_string();
    Ok(Request { edits: vec![Edit { target, base: given("--base"), change }], reads, ..Request::default() })
}

fn errors(edited: &Edited) -> String {
    let (all, sources) = edited.diagnostics();
    all.into_iter().map(|d: &Diag| d.human(sources)).collect()
}

fn human(edited: &Edited, written: bool) -> String {
    let mut status = if written { "written" } else { "not written" }.to_string();
    let (changes, checks) = match &edited.came {
        Came::Refused(r) => {
            let current: String =
                r.current.iter().map(|c| format!("{}  {}\n{}\n\n", c.decl, c.handle, c.text)).collect();
            let instead = r.instead.iter().map(|r| format!("this does it, with `-`: {}\n", Json::from(r.json())));
            return format!("{status}\n{current}{}", instead.collect::<String>());
        }
        Came::Stopped { stopped, changes } => (changes, format!("the {} stage has errors\n", stopped.stage().as_str())),
        Came::Made(m) => {
            let r = &m.rerun;
            let red: String = r
                .affected
                .iter()
                .filter(|c| c.status != Status::Pass)
                .map(|c| format!("  {:<8} {}\n", c.status.as_str(), c.name))
                .collect();
            if !r.green() {
                let red = r.affected.iter().filter(|c| c.status != Status::Pass && !c.blocked_by_foreign()).count();
                let are = if red == 1 { "is" } else { "are" };
                status += &format!(", and red: {} {are} not green", render::count(red, "check"));
            }
            let count = |s| r.count(s);
            let line = format!(
                "{} checks affected: {} passed, {} failed, {} blocked; {} others passed before, {} have no known result\n",
                r.affected.len(),
                count(Status::Pass),
                count(Status::Fail),
                count(Status::Blocked),
                r.others.passed,
                r.others.unknown,
            );
            (&m.changes, line + &red)
        }
    };
    format!("{status}\n{}{checks}", listed(changes))
}

fn listed(c: &Changes) -> String {
    let mut out = String::new();
    for (from, to) in &c.moved {
        out += &format!("{from} -> {to}\n");
    }
    for x in &c.changed {
        out += &format!("{}  {}\n", x.decl, x.handle);
        if let Some(text) = &x.text {
            out += &render::indented(text);
        }
    }
    for (what, names) in [("removed", &c.removed), ("only call it by its new name", &c.follow)] {
        if !names.is_empty() {
            out += &format!("{what}: {}\n", names.join(", "));
        }
    }
    for x in &c.taken {
        out +=
            &format!("{} is taken by an arm that does not name it, in {}\n  {}  {}\n", x.variant, x.decl, x.at, x.arm);
    }
    out
}
