//! What a program answers to one question, as a row of a table or a test of the module it is about.

use crate::diff::{Called, Left, Parting, Place};
use crate::edit::{Change, Edit, Place as At};
use crate::gave::{Gave, labels};
use crate::rows::{args, in_a_test, params_of, reply, row, set};
use crate::story::words;
use spec_lang_engine::Value;
use spec_lang_engine::display::{is_said, show, show_in};
use spec_lang_ir::*;
use spec_lang_testing::{Check, Table, checks};
use spec_lang_types::Checked;

/// Whose answer: the program's as it is, or that of the changed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    Today,
    Changed,
}

/// One question, to be written down.
pub(super) struct Pin<'a> {
    program: &'a Checked,
    p: &'a Program,
    parting: &'a Parting,
}

/// An answer to it, written down.
#[derive(Clone, Debug)]
pub(super) struct Pinned {
    target: String,
    of: DeclRef,
    home: ModuleId,
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    Row(String),
    /// A test but for its name, and what it could be called.
    Test {
        name: String,
        given: String,
        body: String,
    },
}

impl Pinned {
    /// `promote_fails_not_found`; empty for a row.
    pub(super) fn name(&self) -> &str {
        if let What::Test { name, .. } = &self.what { name } else { "" }
    }

    /// The edit that puts it into the program, a test by this name.
    pub(super) fn edit(&self, name: &str) -> Edit {
        let change = match &self.what {
            What::Row(row) => Change::Add { place: Some(At::End("case".into())), with: row.clone() },
            What::Test { given, body, .. } => {
                Change::Add { place: None, with: format!("{given}test {name} = {{\n{body}}}") }
            }
        };
        Edit { target: self.target.clone(), base: None, change }
    }

    /// The check that this edit makes, in a program that has it.
    pub(super) fn check(&self, there: &Program, name: &str) -> Option<Check> {
        let plain = |text: &str| text.split_whitespace().collect::<String>();
        let is_it = |c: &Check| match (c, &self.what) {
            (Check::Row(Table::Fn(f), i), What::Row(row)) => {
                DeclRef::Fn(*f) == self.of && plain(there.snippet(there.func(*f).cases[*i].span)) == plain(row)
            }
            (Check::Test(t), What::Test { .. }) => {
                let info = &there.test(*t).info;
                info.module == self.home && info.name == name
            }
            _ => false,
        };
        checks(there).into_iter().find(is_it)
    }

    /// The `fn` whose table gets a row.
    pub(super) fn table(&self) -> Option<DeclRef> {
        matches!(self.what, What::Row(_)).then_some(self.of)
    }
}

impl<'a> Pin<'a> {
    pub(super) fn of(program: &'a Checked, parting: &'a Parting) -> Self {
        Pin { program, p: &program.prog, parting }
    }

    /// Whether some value of it is `@pii` or `@secret`: no question shows one, and a test with a hole for it says nothing.
    pub(super) fn hides(&self) -> bool {
        let (p, q) = (self.p, self.parting);
        let calls = q.given.iter().chain(&q.before).chain([&q.call]);
        let args = calls.flat_map(|c| params_of(p, c.to).iter().zip(&c.args));
        let args = args.map(|(x, v)| (p.labels_of(&x.labels, &x.ty), v));
        let world = p.states.iter().zip(q.world.iter().flat_map(|w| &w.states)).zip(&q.initial.states);
        let world = world.filter(|((_, v), first)| v != first);
        let world = world.map(|((s, v), _)| (p.labels_of(&s.info.labels, &s.ty), v));
        let left = q.left.iter().flat_map(|x| x.values.iter().flatten().chain(&x.key).map(|v| (x.labels, v)));
        let is_open = args.chain(world).chain(left).all(|(labels, v)| is_said(p, labels, v));
        !(is_open && q.gave.iter().all(|gave| gave.is_said(p, self.reply())))
    }

    /// The labels of what is answered.
    fn reply(&self) -> LabelSet {
        labels(self.program, self.parting.call.to)
    }

    fn home(&self) -> ModuleId {
        self.p.info(self.parting.call.to).module
    }

    /// A call of a `fn` that leans on nothing but its arguments goes into its table. What a use of a kind stands for has
    /// none.
    fn is_row(&self) -> bool {
        let q = self.parting;
        let leans = q.world.is_some() || q.now != 0 || !q.given.is_empty() || !q.before.is_empty();
        let (p, to) = (self.p, q.call.to);
        matches!(to, DeclRef::Fn(_)) && !p.is_part(to) && !leans && !params_of(p, to).is_empty()
    }

    /// `None`: no test of that module can say it.
    pub(super) fn write(&self, whose: Whose) -> Option<Pinned> {
        let (p, q, home) = (self.p, self.parting, self.home());
        let info = p.info(q.call.to);
        if !self.is_row() {
            let of = in_a_test(&info.name);
            let name = match &q.gave[whose as usize] {
                Gave::Refused(f) => format!("{of}_fails_{}", words(&f.name).replace(' ', "_")),
                _ => format!("{of}_works"),
            };
            let (given, body) = self.test(whose)?;
            let target = p.module(home).name.clone();
            return Some(Pinned { target, of: q.call.to, home, what: What::Test { name, given, body } });
        }
        let row = row(p, home, params_of(p, q.call.to), &q.call.args, self.reply(), &q.gave[whose as usize])?;
        Some(Pinned { target: p.qualified(info), of: q.call.to, home, what: What::Row(row) })
    }

    /// Its `@given` and its body.
    fn test(&self, whose: Whose) -> Option<(String, String)> {
        let (p, q, home) = (self.p, self.parting, self.home());
        let at = (q.now != 0).then(|| format!("clock.at({})", show(p, &Value::Time(q.now))));
        let (at_first, later) = if q.before.is_empty() { (at, None) } else { (None, at) };
        let mut given: Vec<String> = at_first.into_iter().collect();
        for pretend in &q.given {
            given.push(self.call(pretend)?);
        }
        for ((s, v), first) in p.states.iter().zip(q.world.iter().flat_map(|w| &w.states)).zip(&q.initial.states) {
            if v != first {
                // Only a test of its own module starts from another value.
                (s.info.module == home).then(|| given.push(set(p, home, s, v)))?;
            }
        }
        let mut body = Vec::new();
        for call in &q.before {
            body.push(self.call(call)?);
        }
        body.extend(later);
        let replies = [Whose::Today, Whose::Changed].map(|w| reply(p, home, self.reply(), &q.gave[w as usize]));
        let call = self.call(&q.call)?;
        body.push(match replies[whose as usize].as_deref()? {
            "()" => call,
            gives => format!("{call} -> {gives}"),
        });
        if replies[0] == replies[1] {
            body.extend(q.left.iter().map(|x| self.left(x, whose)).collect::<Option<Vec<_>>>()?);
        }
        let given = if given.is_empty() { String::new() } else { format!("@given({})\n", given.join(", ")) };
        Some((given, body.iter().map(|line| format!("  {line};\n")).collect()))
    }

    fn call(&self, c: &Called) -> Option<String> {
        let name = self.p.name_in(self.home(), c.to)?;
        Some(format!("{name}({})", args(self.p, self.home(), params_of(self.p, c.to), &c.args)))
    }

    /// What a call left behind: `assert seats.get(Seat(1, user: 2)) == None`.
    fn left(&self, x: &Left, whose: Whose) -> Option<String> {
        let (p, home) = (self.p, self.home());
        let place = match x.place {
            Place::State(s) => p.name_in(home, DeclRef::State(s))?,
            Place::Shown(e) => format!("{}.{}", p.name_in(home, DeclRef::Handler(e.handler))?, p.effect_op(e)?.name),
            Place::Owned(_) | Place::Sent(_) => return None,
        };
        let value = x.values[whose as usize].as_ref().map(|v| show_in(p, x.labels, v, home));
        Some(match &x.key {
            None => format!("assert {place} == {}", value?),
            Some(key) => {
                let entry = format!("{place}.get({})", show_in(p, x.labels, key, home));
                format!("assert {entry} == {}", value.map_or_else(|| "None".to_string(), |v| format!("Some({v})")))
            }
        })
    }
}
