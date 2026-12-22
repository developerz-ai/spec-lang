//! `--coverage`: what of a program no check of the run came to.

use super::Suite;
use crate::reply::Reply;
use spec_lang_cache::{Tested, watched};
use spec_lang_ir::Program;
use spec_lang_testing::{Check, Config, Coverage, Uncovered, What};
use spec_lang_wire::{Json, Object};

impl Suite {
    /// `chosen`, each run whatever is known of it.
    pub fn run_watched(&self, chosen: &[Check], config: Config) -> (Tested, Coverage) {
        watched(&self.loaded.program, chosen, config)
    }
}

/// `reply` with what nobody exercised.
pub fn with_coverage(reply: Reply, coverage: &Coverage, p: &Program) -> Reply {
    let of =
        |is: fn(What) -> bool| coverage.uncovered.iter().filter(|u| is(u.what)).map(|u| json(u, p)).collect::<Json>();
    let uncovered = Object::new()
        .set("bodies", of(|w| w == What::Body))
        .set("guards", of(|w| matches!(w, What::Guard | What::Edge)))
        .set("branches", of(|w| matches!(w, What::If | What::While | What::Arm)));
    let derived_only: Vec<Json> = coverage.derived_only.iter().map(|name| Json::from(name.as_str())).collect();
    reply.with("uncovered", uncovered).with("derivedOnly", derived_only)
}

fn json(u: &Uncovered, p: &Program) -> Object {
    Object::new()
        .set("decl", p.qualified(p.info(u.decl)))
        .set("what", u.what.as_str())
        .set("text", p.snippet(u.at))
        .set("at", p.location(u.at).to_string())
        .set("missing", u.missing)
        .set_opt("nearest", u.nearest.map(|n| n.to_string()))
}
