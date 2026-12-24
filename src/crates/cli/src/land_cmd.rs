//! `spec-lang land`: whether a change may go in.

use crate::args::Args;
use crate::render::{self, complain, emit, tell};
use spec_lang_verbs::Overlay;
use spec_lang_verbs::diff::NoSides;
use spec_lang_verbs::land::{Verdict, land};

/// Something is weaker, and nobody has said why: a person has to, and nothing is wrong with the program.
const UNSAID: u8 = 3;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let (json, markdown) = (args.has("--json"), args.has("--markdown"));
    if json && markdown {
        return Err("--json and --markdown are two forms of one answer".into());
    }
    let config = args.config()?;
    let (base, root) = match args.words[..] {
        [base] => (base, args.nearest()?),
        [base, project] => (base, project.into()),
        [] => return Err("name what the change goes into: a branch or a commit, `spec-lang land main`".into()),
        [_, _, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    let landing = match land(&root, base, &Overlay::new(), config) {
        Ok(landing) => landing,
        Err(why) => {
            match &why {
                _ if json => render::reply(why.reply("land")),
                NoSides::Stopped(_, stopped) if markdown => {
                    let errors = render::count(stopped.errors().len(), "error");
                    let said = render::diags(stopped.errors(), stopped.sources());
                    emit(&format!("### Does not land: the program has {errors}\n\n```text\n{said}```\n"));
                }
                NoSides::Asked(why) => complain(&format!("error: {why}\n")),
                NoSides::Stopped(_, stopped) => complain(&render::diags(stopped.errors(), stopped.sources())),
            }
            return Ok(1);
        }
    };
    if json {
        render::reply(landing.reply());
    } else if markdown {
        emit(&landing.markdown());
    } else {
        tell(&landing.text());
    }
    Ok(match landing.verdict() {
        Verdict::Lands => 0,
        Verdict::Red => 1,
        Verdict::Weaker => UNSAID,
    })
}
