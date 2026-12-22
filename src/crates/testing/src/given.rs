//! The items of one `@given`, put together: each says something of the world the test starts in, and none is overruled
//! without a word.

use spec_lang_diag::Diag;
use spec_lang_engine::World;
use spec_lang_ir::{ModuleId, Program, StateId};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What the items so far have settled.
#[derive(Debug, Default)]
pub(crate) struct Stated {
    /// The last item, `None` before the first.
    last: Option<Span>,
    /// Each module that one of them gave, with the last that did.
    modules: BTreeMap<ModuleId, Span>,
}

impl Stated {
    /// `state -> value`: it stands on top of a test before it.
    pub(crate) fn place(&mut self, prog: &Program, state: StateId, at: Span) {
        self.last = Some(at);
        self.modules.insert(prog.state(state).info.module, at);
    }

    /// Another test, which ended in `end`: it gives every module that it left other than it `began`, whatever happened
    /// on the way. What an item before it gave stays, and where both gave one module they have to agree.
    pub(crate) fn test(
        &mut self,
        prog: &Program,
        world: &mut World,
        end: World,
        began: &World,
        at: Span,
    ) -> Result<(), Diag> {
        let mut gives: BTreeMap<ModuleId, Vec<usize>> = BTreeMap::new();
        for (i, s) in prog.states.iter().enumerate() {
            gives.entry(s.info.module).or_default().push(i);
        }
        gives.retain(|_, states| states.iter().any(|i| end.states[*i] != began.states[*i]));
        if let Some(before) = self.last.replace(at) {
            for (m, states) in &gives {
                let agree = states.iter().all(|i| end.states[*i] == world.states[*i]);
                if let Some(first) = self.modules.get(m).filter(|_| !agree) {
                    return Err(twice(
                        prog,
                        &format!("leave the module `{}` different", prog.module(*m).name),
                        *first,
                        at,
                    )
                    .with_note("start from a test that does both, or write states after the one test"));
                }
                states.iter().for_each(|i| world.states[*i] = end.states[*i].clone());
            }
            world.now = world.now.max(end.now);
            let flight = Rc::make_mut(&mut world.flight);
            flight.commits = flight.commits.max(end.flight.commits);
            // The replies a rule has kept go with what its calls did.
            for (key, kept) in &end.flight.replies {
                let rule = &prog.rule(key.0).info;
                match flight.replies.get(key) {
                    None => drop(flight.replies.insert(key.clone(), kept.clone())),
                    Some(first) if first == kept => {}
                    Some(_) => {
                        let what = format!("have another reply of `{}` for one key", prog.qualified(rule));
                        return Err(twice(prog, &what, before, at));
                    }
                }
            }
        } else {
            *world = end;
        }
        self.modules.extend(gives.into_keys().map(|m| (m, at)));
        Ok(())
    }
}

/// Two items do `what`, and nothing says which is meant.
pub(crate) fn twice(prog: &Program, what: &str, first: Span, second: Span) -> Diag {
    let (first, then) = (prog.snippet(first), prog.snippet(second));
    Diag::error("E-WORLD", second, format!("`{first}` and `{then}` {what}"))
}
