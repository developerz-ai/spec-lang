//! What is worth keeping of a run: what its report says that the program and the settings do not.

use crate::plan::Check;
use crate::report::{CheckResult, Evidence};
use spec_lang_ir::Program;
use spec_lang_wire::{Json, Object};
use spec_lang_world::{Config, Digest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The traces of a law that started from a random lawful world.
    lawful: u32,
    digest: Option<Digest>,
}

impl Seen {
    pub fn of(result: &CheckResult) -> Seen {
        let lawful = if let Evidence::Traces { lawful, .. } = result.evidence { lawful } else { 0 };
        Seen { lawful, digest: result.digest }
    }

    pub fn evidence(&self, check: Check, config: &Config) -> Evidence {
        Evidence::of(check.kind(), config, self.lawful)
    }

    /// The result again of the check, which passed, under the same settings. `None` when they ask for the digest of a
    /// run that gave none.
    pub fn passed(&self, prog: &Program, check: Check, config: &Config) -> Option<CheckResult> {
        let digest = self.digest.filter(|_| config.digests);
        (digest.is_some() == config.digests)
            .then(|| CheckResult { digest, ..CheckResult::passed(prog, check, self.evidence(check, config)) })
    }

    pub fn json(&self) -> Object {
        Object::new().set("lawful", self.lawful).set_opt("digest", self.digest.map(|d| d.to_string()))
    }

    /// `None` when it is not what [`Seen::json`] writes.
    pub fn read(json: &Json) -> Option<Seen> {
        let digest = match json.get("digest") {
            Some(written) => Some(written.as_str()?.parse().ok()?),
            None => None,
        };
        Some(Seen { lawful: json.get("lawful")?.as_int()?.try_into().ok()?, digest })
    }
}
