//! A write whose entry the text does not tell: whether the rule's `@uses` names it is asked here
//! ([decision 011](../../../../../docs/decisions/011-writes-name-their-entries.md)).

use super::Env;
use super::place::Key;
use crate::display::show_as;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::entries::{Ask, Named};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

/// What the note of the rule that runs names, as read in the world before its body.
#[derive(Clone, Debug)]
pub(crate) struct Names<'p> {
    asks: &'p [Ask],
    entries: Vec<(StateId, Vec<Key>)>,
}

impl<'p> Interp<'p> {
    /// The body of `r`. What its note names is read before it, for the writes in it that have to ask: in a task by the
    /// body itself, so the journal has it, and a body that runs again names the same entries.
    pub(crate) fn named_body(&mut self, env: &mut Env, r: &'p RuleDecl) -> Halted<Value> {
        let names = self.names(env, r)?;
        let callers = std::mem::replace(&mut self.names, names);
        let gave = self.body(env, &r.info, &r.params, &r.body);
        self.names = callers;
        gave
    }

    /// The entries that `r` names, for a rule that has to ask.
    fn names(&mut self, env: &mut Env, r: &'p RuleDecl) -> Halted<Option<Names<'p>>> {
        if r.asks.is_empty() {
            return Ok(None);
        }
        let mut entries = Vec::new();
        for s in r.entries.iter().filter_map(Named::state).filter(|s| r.asks.iter().any(|a| a.state == *s)) {
            if !entries.iter().any(|(of, _)| *of == s) {
                entries.extend(self.entries_of(env, r, s)?.into_iter().map(|path| (s, path)));
            }
        }
        Ok(Some(Names { asks: &r.asks, entries }))
    }

    /// The entries of `s` that the note of `r` names. A key that fails names none, and a new id is known where it has
    /// its name.
    fn entries_of(&mut self, env: &mut Env, r: &'p RuleDecl, s: StateId) -> Halted<Vec<Vec<Key>>> {
        let mut out = Vec::new();
        for n in r.entries.iter().filter(|n| n.state() == Some(s) && !entries::is_new(self.prog, n)) {
            match self.keys(env, &n.place) {
                Ok(path) => out.push(path),
                Err(Halt::Fail(_)) => {}
                Err(halt) => return Err(halt),
            }
        }
        Ok(out)
    }

    /// Before a write at `p`, whose keys are `keys` and then `last`: `E-CLAIM` unless the rule's note names it.
    pub(super) fn ask_write(&mut self, p: &Place, keys: &[Key], last: Option<&Value>) -> Halted<()> {
        let Some(asked) = self.asked(p.span, None) else { return Ok(()) };
        let last = last.map(|k| Key::Index(k.clone()));
        let path: Vec<Key> = keys.iter().cloned().chain(last).collect();
        self.must_be_named(&asked, &path, p.span)
    }

    /// Before a call of `r`: what its note names has to be named by the caller's too.
    pub(super) fn ask_call(&mut self, r: RuleId, args: &[Option<Value>], at: Span) -> Halted<()> {
        let d = self.prog.rule(r);
        let states: Vec<StateId> = d.entries.iter().filter_map(Named::state).collect();
        if !states.iter().any(|s| self.asked(at, Some((r, *s))).is_some()) {
            return Ok(());
        }
        let mut env = self.bind(&d.info, &d.params, args.to_vec())?;
        for (i, s) in states.iter().enumerate().filter(|(i, s)| !states[..*i].contains(s)) {
            let Some(asked) = self.asked(at, Some((r, *s))) else { continue };
            for path in self.entries_of(&mut env, d, states[i])? {
                self.must_be_named(&asked, &path, at)?;
            }
        }
        Ok(())
    }

    /// The question at `at`, if the rule that runs has one there.
    fn asked(&self, at: Span, call: Option<(RuleId, StateId)>) -> Option<Ask> {
        let is_it =
            |a: &&Ask| a.at == at && a.through == call.map(|(r, _)| r) && call.is_none_or(|(_, s)| a.state == s);
        self.names.as_ref()?.asks.iter().find(is_it).copied()
    }

    fn must_be_named(&self, asked: &Ask, path: &[Key], at: Span) -> Halted<()> {
        let Some(names) = &self.names else { return Ok(()) };
        let mut of = names.entries.iter().filter(|(s, _)| *s == asked.state).map(|(_, name)| name);
        if of.clone().any(|name| path.starts_with(name)) {
            return Ok(());
        }
        let p = self.prog;
        let d = p.state(asked.state);
        let state = &d.info.name;
        // The keys come from the arguments of the call, or stand at the write, where its place has their labels.
        let given = asked.through.map_or(&[][..], |r| &p.rule(r).params);
        let of_place = self.labels.at(at).join(p.labels_of(&d.info.labels, &d.ty));
        let labels = given.iter().fold(of_place, |out, x| out.join(self.labels.at(x.span)));
        let shown = |path: &[Key]| {
            let step = |k: &Key| match k {
                Key::Field(f) => format!(".{f}"),
                Key::Index(k) => format!("[{}]", show_as(p, labels, k)),
            };
            format!("{state}{}", path.iter().map(step).collect::<String>())
        };
        let named = of.by_ref().map(|name| shown(name)).collect::<Vec<_>>().join(", ");
        let what = format!("a write to `{}`, which the rule's `@uses` does not name", shown(path));
        Err(Diag::error("E-CLAIM", at, what).with_sides(named, shown(path)).into())
    }
}
