//! Which pretend answers for a handler, told what and at which state.

use super::Interp;
use crate::error::Halted;
use crate::eval::Env;
use crate::machine::Installed;
use crate::value::Value;
use spec_lang_ir::*;

impl Interp<'_> {
    /// `@given(Late(by: 3))`: `pretend` answers for its handler from here on, at its starting state. `args` are what it
    /// is told, bound as a call's are.
    pub fn install(&mut self, pretend: PretendId, args: Vec<Option<Value>>) -> Halted<()> {
        let of = self.prog.pretend(pretend);
        let values = |env: &Env, params: &[Param]| params.iter().filter_map(|p| env.get(p.name).cloned()).collect();
        let env = self.bind(&of.info, &of.config, args)?;
        let config = values(&env, &of.config);
        let env = self.bind_in(env, &of.info, &of.state, vec![None; of.state.len()])?;
        let begins = values(&env, &of.state);
        if let Some(slot) = self.handlers.get_mut(of.handler.index()) {
            slot.clone_from(&begins);
        }
        self.machine.installed.insert(of.handler, Installed { pretend, config, begins });
        Ok(())
    }
}
