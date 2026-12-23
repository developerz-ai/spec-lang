//! What a program answers to one question, as a row of a table or a test of the module it is about, and that check as a
//! story.
//!
//! | Module | Holds |
//! |---|---|
//! | `told` | such a check, run in the program that is to pass it |

mod told;

use crate::diff::{Answer, Called, Left, Place};
use crate::edit::{Change, Edit, Place as At};
use crate::gave::{Gave, labels};
use crate::rows::{args, in_a_test, params_of, reply, row, set};
use crate::story::words;
use spec_lang_engine::Value;
use spec_lang_engine::display::{is_said, show, show_in};
use spec_lang_ir::*;
use spec_lang_testing::{Check, Table, checks};
use spec_lang_types::Checked;
pub(crate) use told::{NotTold, Teller, line, only, said, written};

/// An answer of a program, to be written down.
pub(crate) struct Pin<'a> {
    program: &'a Checked,
    p: &'a Program,
    answer: &'a Answer,
}

/// An answer, written down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pinned {
    target: String,
    of: DeclRef,
    home: ModuleId,
    what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub(crate) fn name(&self) -> &str {
        if let What::Test { name, .. } = &self.what { name } else { "" }
    }

    /// The edit that puts it into the program, a test by this name.
    pub(crate) fn edit(&self, name: &str) -> Edit {
        let change = match &self.what {
            What::Row(row) => Change::Add { place: Some(At::End("case".into())), with: row.clone() },
            What::Test { given, body, .. } => {
                Change::Add { place: None, with: format!("{given}test {name} = {{\n{body}}}") }
            }
        };
        Edit { target: self.target.clone(), base: None, change }
    }

    /// The check that this edit makes, in a program that has it.
    pub(crate) fn check(&self, there: &Program, name: &str) -> Option<Check> {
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
    pub(crate) fn table(&self) -> Option<DeclRef> {
        matches!(self.what, What::Row(_)).then_some(self.of)
    }
}

impl<'a> Pin<'a> {
    pub(crate) fn of(program: &'a Checked, answer: &'a Answer) -> Self {
        Pin { program, p: &program.prog, answer }
    }

    /// Whether some value of it is `@pii` or `@secret`: nobody is shown one, and a test with a hole for it says nothing.
    pub(crate) fn hides(&self) -> bool {
        let (p, q) = (self.p, self.answer);
        let calls = q.given.iter().chain(&q.before).chain([&q.call]);
        let args = calls.flat_map(|c| params_of(p, c.to).iter().zip(&c.args));
        let args = args.filter_map(|(x, v)| Some((p.labels_of(&x.labels, &x.ty), v.as_ref()?)));
        let world = p.states.iter().zip(q.world.iter().flat_map(|w| &w.states)).zip(&q.initial.states);
        let world = world.filter(|((_, v), first)| v != first);
        let world = world.map(|((s, v), _)| (p.labels_of(&s.info.labels, &s.ty), v));
        let left = q.left.iter().flat_map(|x| x.value.iter().chain(&x.key).map(|v| (x.labels, v)));
        let is_open = args.chain(world).chain(left).all(|(labels, v)| is_said(p, labels, v));
        !(is_open && q.gave.is_said(p, self.reply()))
    }

    /// The labels of what is answered.
    fn reply(&self) -> LabelSet {
        labels(self.program, self.answer.call.to)
    }

    fn home(&self) -> ModuleId {
        self.p.info(self.answer.call.to).module
    }

    /// The arguments of a call that leans on nothing else go into the table of the `fn`. What a use of a kind stands for
    /// has none.
    fn row(&self) -> Option<Vec<Value>> {
        let (p, q) = (self.p, self.answer);
        let to = q.call.to;
        let leans = q.world.is_some() || q.now != 0 || !q.given.is_empty() || !q.before.is_empty();
        let has_table = matches!(to, DeclRef::Fn(_)) && !p.is_part(to) && !params_of(p, to).is_empty();
        q.call.args.iter().cloned().collect::<Option<_>>().filter(|_| has_table && !leans)
    }

    /// `None`: no test of that module can say it.
    pub(crate) fn write(&self) -> Option<Pinned> {
        let (p, q, home) = (self.p, self.answer, self.home());
        let info = p.info(q.call.to);
        if let Some(given) = self.row() {
            let row = row(p, home, params_of(p, q.call.to), &given, self.reply(), &q.gave)?;
            return Some(Pinned { target: p.qualified(info), of: q.call.to, home, what: What::Row(row) });
        }
        let of = in_a_test(&info.name);
        let name = match &q.gave {
            Gave::Refused(f) => format!("{of}_fails_{}", words(&f.name).replace(' ', "_")),
            _ => format!("{of}_works"),
        };
        let (given, body) = self.test()?;
        let target = p.module(home).name.clone();
        Some(Pinned { target, of: q.call.to, home, what: What::Test { name, given, body } })
    }

    /// Its `@given` and its body.
    fn test(&self) -> Option<(String, String)> {
        let (p, q, home) = (self.p, self.answer, self.home());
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
        let mut body = q.before.iter().map(|call| self.call(call)).collect::<Option<Vec<_>>>()?;
        body.extend(later);
        let call = self.call(&q.call)?;
        body.push(match reply(p, home, self.reply(), &q.gave)?.as_str() {
            "()" => call,
            gives => format!("{call} -> {gives}"),
        });
        if q.is_alike {
            // Without it both would pass.
            (!q.left.is_empty()).then_some(())?;
            body.extend(q.left.iter().map(|x| self.left(x)).collect::<Option<Vec<_>>>()?);
        }
        let given = if given.is_empty() { String::new() } else { format!("@given({})\n", given.join(", ")) };
        Some((given, body.iter().map(|line| format!("  {line};\n")).collect()))
    }

    fn call(&self, c: &Called) -> Option<String> {
        let name = self.p.name_in(self.home(), c.to)?;
        Some(format!(
            "{name}({})",
            args(self.p, self.home(), params_of(self.p, c.to), c.args.iter().map(Option::as_ref))
        ))
    }

    /// What a call left behind: `assert seats.get(Seat(1, user: 2)) == None`.
    fn left(&self, x: &Left) -> Option<String> {
        let (p, home) = (self.p, self.home());
        let place = match x.place {
            Place::State(s) => p.name_in(home, DeclRef::State(s))?,
            Place::Shown(e) => format!("{}.{}", p.name_in(home, DeclRef::Handler(e.handler))?, p.effect_op(e)?.name),
        };
        let value = x.value.as_ref().map(|v| show_in(p, x.labels, v, home));
        Some(match &x.key {
            None => format!("assert {place} == {}", value?),
            Some(key) => {
                let entry = format!("{place}.get({})", show_in(p, x.labels, key, home));
                format!("assert {entry} == {}", value.map_or_else(|| "None".to_string(), |v| format!("Some({v})")))
            }
        })
    }
}
