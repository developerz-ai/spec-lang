//! `spec-lang retrace`: the calls that a printed app wrote down, made again.

use crate::args::Args;
use crate::render::{self, tell};
use spec_lang_verbs::retrace::{Verdict, retrace};
use spec_lang_verbs::{Overlay, Project};
use std::io::Read;

/// Some calls were not made again: nobody knows whether they were right.
const PARTLY: u8 = 3;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let json = args.has("--json");
    let config = args.config()?;
    let (log, root) = match args.words[..] {
        [log] => (log, args.nearest()?),
        [log, project] => (log, project.into()),
        [] => return Err("name the log of an app, or - for the standard input: `spec-lang retrace calls.jsonl`".into()),
        [_, _, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    let read = if log == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map(|_| text)
    } else {
        std::fs::read_to_string(log)
    };
    let text = read.map_err(|e| format!("{log}: {e}"))?;
    let (project, loaded) = match Project::open(&root).and_then(|p| Ok((p.check(&Overlay::new())?, p))) {
        Ok((loaded, project)) => (project, loaded),
        Err(stopped) => return Ok(render::stopped(&stopped, "retrace", json)),
    };
    let retraced = match retrace(&project, &loaded, &text, config) {
        Ok(retraced) => retraced,
        Err(why) => return Ok(render::unanswered(&format!("{log}: {why}"), &loaded, "retrace", json)),
    };
    if json {
        render::reply(retraced.reply(&loaded));
    } else {
        tell(&retraced.text(&loaded));
    }
    Ok(match retraced.verdict() {
        Verdict::Agrees => 0,
        Verdict::Wrong => 1,
        Verdict::Partly => PARTLY,
    })
}
