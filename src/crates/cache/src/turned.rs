//! The moment a project is green after it was red, the first time: who sees it is told once what green does not say.

use crate::near::home;
use crate::{Cache, Shelf, Store};
use spec_lang_ident::Hash;
use spec_lang_ir::Program;
use spec_lang_wire::{Json, sha256};

const RED: &str = "red";
const TOLD: &str = "told";

impl Store {
    /// Somebody is shown that `p` is red.
    pub fn is_red(&self, p: &Program) {
        if let Some((cache, at)) = self.turned(p)
            && cache.get(Shelf::Turned, &at).is_none()
        {
            cache.put(Shelf::Turned, &at, RED);
        }
    }

    /// Somebody is shown that `p` is green. Whether it was red before, and this is the first time that it is not.
    pub fn turns_green(&self, p: &Program) -> bool {
        let Some((cache, at)) = self.turned(p) else { return false };
        let was_red = cache.get(Shelf::Turned, &at).as_ref().and_then(Json::as_str) == Some(RED);
        if was_red {
            cache.put(Shelf::Turned, &at, TOLD);
        }
        was_red
    }

    fn turned(&self, p: &Program) -> Option<(&Cache, Hash)> {
        let Store::On(cache) = self else { return None };
        Some((cache, Hash(sha256(&[home(p)?.as_bytes()]))))
    }
}
