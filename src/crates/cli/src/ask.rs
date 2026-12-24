//! What `test` answers without running the checks: `--find` and `--replay`.

use crate::render::{self, tell};
use spec_lang_cache::{Replayed, Store, replay};
use spec_lang_testing::Config;
use spec_lang_verbs::Project;
use spec_lang_verbs::test::{self, Answer, NoAnswer, Search, Suite};

/// A run on which something is true. The exit code is 0 when there is one.
pub fn find(project: &Project, suite: &Suite, question: &str, module: Option<&str>, config: Config, json: bool) -> u8 {
    let loaded = &suite.loaded;
    let search = match test::find(project, loaded, question, module, config) {
        Ok(search) => search,
        Err(why) => {
            match (&why, json) {
                (_, true) => render::reply(why.reply(loaded)),
                (NoAnswer::Asked(why), false) => render::complain(&format!("error: {why}\n")),
                (NoAnswer::Broken(stopped), false) => tell(&render::diags(stopped.errors(), stopped.sources())),
                (NoAnswer::Stopped(at), false) => tell(&at.1.human(&at.0.program.prog.sources)),
            }
            return 1;
        }
    };
    let found = matches!(search.answer, Answer::Found(_));
    if json {
        render::reply(search.reply(loaded, question));
    } else {
        tell(&shown(&search));
    }
    u8::from(!found)
}

fn shown(search: &Search) -> String {
    let mut out = match &search.answer {
        Answer::Found(c) => format!("found{}\n", c.steps()),
        Answer::NotAmong { traces, steps } => format!("none in {traces} traces of up to {steps} steps\n"),
    };
    if !search.left_out.is_empty() {
        out += &format!("not called: {}, which only a backend runs\n", search.left_out.join(", "));
    }
    out
}

/// A kept counterexample, on the program as it is. The exit code is 1 when it breaks its check still.
pub fn again(suite: &Suite, handle: &str, config: Config, store: &Store, json: bool) -> u8 {
    let loaded = &suite.loaded;
    let replayed = match replay(&loaded.program, config, store, handle) {
        Ok(replayed) => replayed,
        Err(why) => return render::unanswered(&why, loaded, "test", json),
    };
    let Replayed { check, broken } = &replayed;
    if json {
        render::reply(test::replayed(loaded, handle, &replayed));
    } else {
        let how = if broken.is_some() { "breaks still" } else { "does not break any more" };
        let shown = broken.as_ref().map(|d| d.human(&loaded.program.prog.sources)).unwrap_or_default();
        tell(&format!("{handle}: {check} {how}\n{shown}"));
    }
    u8::from(broken.is_some())
}
