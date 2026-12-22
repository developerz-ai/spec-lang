//! `spec-lang view`: one declaration and what checks it, or the program as pseudocode or a diagram.

use crate::args::Args;
use crate::render::{self, emit};
use spec_lang_verbs::view::{Answer, DiagramKind, Format, Question, answer};
use spec_lang_verbs::{Overlay, Project};

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &["--json"], &["--as", "--kind", "--format"])?;
    let (project, words) = args.project(1)?;
    let question = question(&args, words.first().copied())?;
    let json = args.has("--json");
    let loaded = match Project::open(&project).and_then(|p| p.load(&Overlay::new())) {
        Ok(loaded) => loaded,
        Err(stopped) => return Ok(render::stopped(&stopped, "view", json)),
    };
    match answer(&loaded, &question) {
        Ok(answer) if json => render::reply(answer.reply(&loaded)),
        Ok(Answer::Card(card)) => emit(&render::card(&card)),
        Ok(Answer::Text(text)) => emit(&format!("{}\n", text.strip_suffix('\n').unwrap_or(&text))),
        Err(why) => return Ok(render::unanswered(&why, &loaded, "view", json)),
    }
    Ok(0)
}

fn question(args: &Args<'_>, subject: Option<&str>) -> Result<Question, String> {
    let how = args.value("--as");
    if how != Some("diagram")
        && let Some(flag) = ["--kind", "--format"].into_iter().find(|f| args.has(f))
    {
        return Err(format!("{flag} goes with --as diagram"));
    }
    let subject = subject.map(str::to_string);
    match how {
        None => subject.map(Question::Decl).ok_or_else(|| "missing <decl>".into()),
        Some("pseudo") => Ok(Question::Pseudo { module: subject }),
        Some("diagram") => {
            let kind = args.value("--kind").ok_or("--as diagram needs --kind <kind>")?;
            let kind = DiagramKind::parse(kind).map_err(|e| e.to_string())?;
            let format = args.value("--format").map_or(Ok(Format::Markdown), Format::parse);
            Ok(Question::Diagram { kind, format: format.map_err(|e| e.to_string())?, subject })
        }
        Some(other) => Err(format!("--as takes `pseudo` or `diagram`, found {other:?}")),
    }
}
