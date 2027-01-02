//! What a test has told the handlers, and what they hold of what they were asked: no part of a world, and with it the
//! end of a test, from which another one starts. A record (`Pretend::records`) is left out: it is as it began.

use super::Installed;
use super::faults::Faults;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::HandlerId;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Answering {
    /// The pretend that answers for each handler, and what that is configured with.
    installed: BTreeMap<HandlerId, Installed>,
    /// What each pretend holds, by its handler.
    holds: Vec<Vec<Value>>,
    /// What is to go wrong and has not yet.
    pub faults: Faults,
}

impl Answering {
    /// Whether `h` is another one than in `other`: a pretend stands in its place, or it holds something else.
    pub fn differs(&self, other: &Answering, h: HandlerId) -> bool {
        let of = |t: &Answering| (t.installed.get(&h).cloned(), t.holds.get(h.index()).cloned());
        of(self) != of(other)
    }

    /// Whether another pretend answers for `h` than in `other`, or one that is configured otherwise.
    pub fn installs_another(&self, other: &Answering, h: HandlerId) -> bool {
        self.installed.get(&h) != other.installed.get(&h)
    }
}

impl Interp<'_> {
    pub fn answering(&self) -> Answering {
        let mut holds = self.handlers.clone();
        for (h, installed) in &self.machine.installed {
            let Some(held) = holds.get_mut(h.index()) else { continue };
            let records = &self.prog.pretend(installed.pretend).records;
            for ((v, begins), _) in
                held.iter_mut().zip(&installed.begins).zip(records).filter(|(_, is_record)| **is_record)
            {
                v.clone_from(begins);
            }
        }
        Answering { installed: self.machine.installed.clone(), holds, faults: self.machine.faults }
    }

    /// `h` is as `from` has it.
    pub fn takes_over(&mut self, from: &Answering, h: HandlerId) {
        if let (Some(installed), Some(holds)) = (from.installed.get(&h), from.holds.get(h.index())) {
            self.machine.installed.insert(h, installed.clone());
            self.handlers[h.index()].clone_from(holds);
        }
    }
}
