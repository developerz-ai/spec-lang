//! One question to a program and to the same one with a change in a body: every declaration of the one is in the other,
//! under the same number and with the same types, so what was found is said in the values of the first.

use super::ask::{Asks, Call, Case, Duo, Left, Place};
use super::look::{Found, look};
use super::pair::{Pairs, Which};
use crate::Loaded;
use crate::gave::Gave;
use spec_lang_engine::{Value, World};
use spec_lang_ir::{DeclRef, Effect, Expr, ExprKind, HandlerId, LabelSet};
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// A call, or a pretend and what it is told.
#[derive(Clone, Debug)]
pub(crate) struct Called {
    pub(crate) to: DeclRef,
    pub(crate) args: Vec<Value>,
}

/// The smallest question found that tells a program from its changed one.
#[derive(Clone, Debug)]
pub(crate) struct Parting {
    /// The pretends that answer in place of those that do so unasked.
    pub(crate) given: Vec<Called>,
    /// The world of the program at its beginning.
    pub(crate) initial: World,
    /// The world it starts in, where that is not the initial one.
    pub(crate) world: Option<World>,
    /// What is called first.
    pub(crate) before: Vec<Called>,
    /// The time when it is asked, in nanoseconds since the world began.
    pub(crate) now: i128,
    pub(crate) call: Called,
    /// What the program answers, and the changed one.
    pub(crate) gave: [Gave; 2],
    /// What they leave behind, as a test can read it.
    pub(crate) left: Vec<Left>,
}

/// What came of asking a program and its changed one.
pub(crate) enum Parted {
    /// Nothing was found on which they differ.
    Alike,
    /// Something was, and one of the two gives no answer to it: it is not a value of the type, or there is no end.
    Unsaid,
    At(Box<Parting>),
}

/// The first of `asked`, `fn`s and rules of `program`, that answers differently in `changed`, and to what.
pub(crate) fn parting(
    program: &Loaded<Checked>,
    changed: &Loaded<Checked>,
    asked: &[DeclRef],
    config: Config,
) -> Parted {
    let index = program.index();
    let pairs = Pairs::of([&program.program.prog, &changed.program.prog], index, changed.index());
    let Ok(mut duo) = Duo::of(&pairs, [&program.program, &changed.program], config) else { return Parted::Unsaid };
    let mut nothing = Parted::Alike;
    for d in asked {
        let (Some(there), Some(entry)) = (pairs.there(Which::Old, *d), index.get(*d)) else { continue };
        for found in look(&mut duo, [*d, there], &entry.id, 1, config).found {
            let answers = !found.apart.gave.iter().any(Gave::is_silent);
            match in_first(&duo, found).filter(|_| answers) {
                Some(parting) => return Parted::At(Box::new(parting)),
                None => nothing = Parted::Unsaid,
            }
        }
    }
    nothing
}

fn in_first(duo: &Duo<'_>, f: Found) -> Option<Parting> {
    let side = f.case.side;
    let called = |c: &Call| {
        let (to, args) = duo.args(Which::Old, side, c).ok()?;
        Some(Called { to, args: args.into_iter().collect::<Option<_>>()? })
    };
    let Asks::Call(call) = &f.case.asks else { return None };
    let at_first = [duo.interp(Which::Old).ok()?.world, duo.interp(Which::New).ok()?.world];
    let world = match (&f.case.world, side) {
        (Some(world), Which::New) => Some(duo.shapes.world(side, world, &at_first).ok()?),
        (world, _) => world.clone(),
    };
    let initial = at_first[0].clone();
    let (mut left, mut senders) = (Vec::new(), BTreeMap::<HandlerId, LabelSet>::new());
    for x in f.apart.differs {
        match x.left.place {
            Place::Sent(handler) => {
                let labels = senders.entry(handler).or_insert(LabelSet::NONE);
                *labels = labels.join(x.left.labels);
            }
            // Only a law counts what is owned.
            Place::Owned(_) => {}
            Place::State(_) | Place::Shown(_) => left.push(x.left),
        }
    }
    senders.into_iter().for_each(|(handler, labels)| left.extend(shown(duo, &f.case, handler, labels)));
    Some(Parting {
        given: f.case.given.iter().map(called).collect::<Option<_>>()?,
        world: world.filter(|w| w.states != at_first[0].states),
        initial,
        before: f.case.before.iter().map(called).collect::<Option<_>>()?,
        now: f.case.now,
        call: called(call)?,
        gave: f.apart.gave,
        left,
    })
}

/// What a test reads of the pretend of `handler` after `case`, where that is not alike: `out.text`. What it keeps has
/// these labels, and so has whatever is made of it.
fn shown(duo: &Duo<'_>, case: &Case, handler: HandlerId, labels: LabelSet) -> Vec<Left> {
    let Ok((_, [mut old, mut new])) = duo.asked(case) else { return Vec::new() };
    let of = duo.pairs.program(Which::Old).handler(handler);
    let read = |(op, _)| {
        let place = Effect { handler, op };
        let e = Expr::new(ExprKind::EffectRead(place), of.info.span);
        let values = [old.eval_closed(&e).ok()?, new.eval_closed(&e).ok()?];
        let left = Left { place: Place::Shown(place), labels, key: None, values: values.map(Some) };
        (left.values[0] != left.values[1]).then_some(left)
    };
    // Nobody knows what to give one that takes something.
    (0..).zip(&of.ops).filter(|(_, op)| op.params.is_none()).filter_map(read).collect()
}
