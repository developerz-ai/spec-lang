//! What two items of one `@given` say differently, as far as it is known before anything runs: which pretend answers for
//! a handler, and what a place inside a state holds. What two tests leave in the states is asked when they have run
//! (`expand/given.rs`).

use crate::eval::value::Value;
use crate::eval::{Env, Machine};
use crate::node::{Expr, PlaceRoot};
use crate::program::*;
use spec_lang_diag::Diag;
use spec_lang_ir::{HandlerId, PretendId, TestId};
use std::collections::BTreeMap;

/// A pretend that a test installs, and what its configuration is then.
#[derive(Clone)]
struct Runs<'l> {
    pretend: PretendId,
    args: &'l [Option<Expr>],
    told: Vec<Value<'l>>,
}

/// By handler, what a test runs where that is not what a machine begins with.
type Answers<'l> = BTreeMap<HandlerId, Runs<'l>>;

/// The tests that a test or a law starts from.
fn parents(given: &[Given]) -> impl Iterator<Item = TestId> {
    given.iter().filter_map(|g| match g {
        Given::Test(test) | Given::Join { test, .. } => Some(*test),
        Given::Place { .. } | Given::Do(_) | Given::Install { .. } => None,
    })
}

/// Refuses each `@given` whose items say one thing twice, `E-WORLD`. One that names several tests gets the pretends
/// they ran as items of its own, so no runtime has to choose between them.
pub(super) fn settle(lir: &mut Lir) -> Result<(), Vec<Diag>> {
    // A program that does not start says so in each of its checks.
    let Ok(m) = Machine::new(lir) else { return Ok(()) };
    let mut worlds = Worlds { begins: m.fork(), m, lir };
    let (mut errors, mut inherited) = (Vec::new(), Vec::new());
    let tests = (0..).map(TestId).zip(&lir.tests).map(|(id, t)| (Some(id), &t.info, &t.given));
    for (test, info, given) in tests.chain(lir.laws.iter().map(|l| (None, &l.info, &l.given))) {
        errors.extend(worlds.given_twice(info, given));
        let mut more = Vec::new();
        if parents(given).nth(1).is_some() {
            match worlds.inherited(info, given, &mut test.into_iter().collect()) {
                Ok(from) => {
                    let own = |h: &HandlerId| installs(given).any(|(p, _)| lir.pretends[p.index()].handler == *h);
                    let from = from.into_iter().filter(|(h, _)| !own(h));
                    more.extend(from.map(|(_, x)| Given::Install { pretend: x.pretend, args: x.args.to_vec() }));
                }
                Err(clash) => errors.extend(clash),
            }
        }
        inherited.push(more);
    }
    let all = lir.tests.iter_mut().map(|t| &mut t.given).chain(lir.laws.iter_mut().map(|l| &mut l.given));
    for (given, more) in all.zip(inherited) {
        given.splice(0..0, more);
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// The pretends that a `@given` names itself.
fn installs(given: &[Given]) -> impl Iterator<Item = (PretendId, &[Option<Expr>])> {
    given.iter().filter_map(|g| match g {
        Given::Install { pretend, args } => Some((*pretend, args.as_slice())),
        _ => None,
    })
}

struct Worlds<'l> {
    lir: &'l Lir,
    /// The machine at its beginning, which is never changed.
    begins: Machine<'l>,
    m: Machine<'l>,
}

impl<'l> Worlds<'l> {
    /// A place inside a state that an item gives and a later one gives anew.
    fn given_twice(&mut self, info: &Info, given: &'l [Given]) -> Option<Diag> {
        let mut before = Vec::new();
        for g in given {
            let Given::Place { place, value } = g else { continue };
            let PlaceRoot::State(state) = place.root else { continue };
            if place.path.is_empty() {
                continue;
            }
            // A key without a value stops the test, which says so.
            let keys = self.m.keys(&mut Env::default(), place).ok()?;
            if before.iter().any(|(s, k): &(_, Vec<_>)| *s == state && k.starts_with(&keys)) {
                let what =
                    format!("two items of the `@given` give one place of `{}`", self.lir.state(state).info.qualified);
                return Some(Diag::error("E-WORLD", value.span, what).with_decl(info.qualified.clone()));
            }
            before.push((state, keys));
        }
        None
    }

    /// What the tests ran that the `given` of a test or a law names. The error is without a text where it is that of
    /// another test, or where a configuration has no value, which the test says when it runs. `path`: the tests that
    /// led here, the one of this `given` too.
    fn inherited(
        &mut self,
        info: &Info,
        given: &'l [Given],
        path: &mut Vec<TestId>,
    ) -> Result<Answers<'l>, Option<Diag>> {
        let lir = self.lir;
        let own = |h: HandlerId| installs(given).any(|(p, _)| lir.pretends[p.index()].handler == h);
        let mut all: BTreeMap<HandlerId, (Runs<'l>, TestId)> = BTreeMap::new();
        for parent in parents(given) {
            if path.contains(&parent) {
                continue;
            }
            for (h, x) in self.answers(parent, path).map_err(|_| None)? {
                if let Some((first, of)) = all.get(&h)
                    && (first.pretend, &first.told) != (x.pretend, &x.told)
                    && !own(h)
                {
                    let name = |t: TestId| &lir.test(t).info.qualified;
                    let handler = &lir.handler(h).name;
                    let what = format!("`{}` and `{}` run another pretend for `{handler}`", name(*of), name(parent));
                    let clash = Diag::error("E-WORLD", info.span, what).with_decl(info.qualified.clone());
                    return Err(Some(clash.with_note("name the one that runs here in this `@given`")));
                }
                all.insert(h, (x, parent));
            }
        }
        Ok(all.into_iter().map(|(h, (x, _))| (h, x)).collect())
    }

    /// What `t` runs: what it has from others, and its own in their place.
    fn answers(&mut self, t: TestId, path: &mut Vec<TestId>) -> Result<Answers<'l>, Option<Diag>> {
        let test = self.lir.test(t);
        path.push(t);
        let mut all = self.inherited(&test.info, &test.given, path)?;
        path.pop();
        for (pretend, args) in installs(&test.given) {
            let decl = &self.lir.pretends[pretend.index()];
            let told = self.told(decl, args).ok_or(None)?;
            all.insert(decl.handler, Runs { pretend, args, told });
        }
        all.retain(|h, x| self.begins.answering(*h) != Some((x.pretend, &x.told)));
        Ok(all)
    }

    /// The configuration of a pretend that is told `args`, its defaults filled in.
    fn told(&mut self, pretend: &'l Pretend, args: &'l [Option<Expr>]) -> Option<Vec<Value<'l>>> {
        let given = args.iter().map(|a| a.as_ref().map(|e| self.m.eval(&mut Env::default(), e)).transpose());
        let given = given.collect::<Result<_, _>>().ok()?;
        self.m.install(pretend, given).ok()?;
        self.m.answering(pretend.handler).map(|(_, told)| told.clone())
    }
}
