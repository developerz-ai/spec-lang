//! What a task writes itself: by its steps, and by all that they cause. What it asks for with such a thing is another in the
//! next try because this one was here.

use super::super::last::Last;
use super::entry::{self, Given, StandsBy, Stored, Stores};
use super::*;
use std::rc::Rc;

/// A place that is written: of which fields of which state.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Write {
    state: StateId,
    fields: Vec<Name>,
    /// Of an entry, `orders[n]`, and not of all of them.
    is_entry: bool,
    /// It puts an entry there, `orders[n] = o`, and takes none away.
    is_put: bool,
    /// It is one more of a set, and leaves the others there.
    is_one_more: bool,
    /// It says alone that there may be an entry behind it where there was none.
    is_new: bool,
    /// What is written is a record that the rule was given.
    given: Option<Given>,
}

/// A step of the task, a call or a start, and what it writes with all that it causes.
pub(super) struct Site {
    pub(super) rule: RuleId,
    /// Where the task that is read does it, by a task that it calls or itself.
    pub(super) at: Span,
    /// Where it stands.
    pub(super) step: Span,
    pub(super) writes: Vec<Write>,
    /// It has a key, so the next try may not do it again.
    pub(super) is_once: bool,
}

impl Write {
    pub(super) fn is_of(&self, state: StateId) -> bool {
        self.state == state
    }

    /// Whether it may undo what `other` has written before.
    fn undoes(&self, other: &Write) -> bool {
        let is_there = self.state == other.state && self.fields.iter().zip(&other.fields).all(|(a, b)| a == b);
        is_there && !(self.is_one_more && other.is_one_more || self.is_new || other.is_new)
    }

    /// Whether what was read at `spot` may be another behind it.
    pub(super) fn touches(&self, spot: &Spot) -> bool {
        let is_there = self.state == spot.state && self.fields.iter().zip(&spot.fields).all(|(a, b)| a == b);
        is_there
            && match spot.of {
                Of::One => !self.is_new,
                Of::Item => self.is_entry && !self.is_new,
                // A field of one of them leaves all of them there.
                Of::All => self.fields.len() <= spot.fields.len(),
            }
    }

    /// Whether what was found at `spot` is there behind it too, though another one may stand in its place.
    pub(super) fn leaves_one(&self, spot: &Spot) -> bool {
        self.is_put || self.is_one_more || self.is_new || self.fields.len() > spot.fields.len()
    }
}

/// What each rule writes and causes, read once for all tasks.
pub(in super::super) struct Causes {
    /// Of each rule by its id: what its own body writes, and the rules that it calls, starts, or causes by an event.
    each: Vec<(Vec<Write>, Vec<RuleId>)>,
    /// With all that is caused, of those that somebody has asked about.
    all: RefCell<BTreeMap<RuleId, Rc<[Write]>>>,
    pub(super) stands_by: StandsBy,
}

impl Causes {
    pub(in super::super) fn new(p: &Program) -> Causes {
        let stands_by = entry::stands_by(p);
        let each = p.rules.iter().map(|d| (written_by(p, d, &stands_by), caused_by(p, d))).collect();
        Causes { each, all: RefCell::default(), stands_by }
    }

    /// The places that `task` writes with the rules that it causes: those it calls or starts, by whatever they call, start or
    /// emit.
    pub(super) fn of(&self, task: RuleId) -> Rc<[Write]> {
        if let Some(known) = self.all.borrow().get(&task) {
            return known.clone();
        }
        let mut seen = vec![false; self.each.len()];
        let (mut out, mut held, mut todo) = (Vec::new(), BTreeSet::new(), vec![task]);
        seen[task.index()] = true;
        while let Some(r) = todo.pop() {
            let (writes, next) = &self.each[r.index()];
            for w in writes {
                // Only of what `task` itself is given somebody knows what it is.
                let given = w.given.clone().filter(|_| r == task);
                let w = Write { given, ..w.clone() };
                if held.insert(w.clone()) {
                    out.push(w);
                }
            }
            todo.extend(next.iter().filter(|r| !std::mem::replace(&mut seen[r.index()], true)));
        }
        let out: Rc<[Write]> = out.into();
        self.all.borrow_mut().insert(task, out.clone());
        out
    }

    /// What `r` writes when it is given `vals`. A record that goes back to where it was read writes the fields that are other
    /// ones in it.
    pub(super) fn given(&self, r: RuleId, vals: &[Val]) -> Vec<Write> {
        let mut out = Vec::new();
        for w in self.of(r).iter() {
            match w.given.as_ref().and_then(|x| x.changes(w.state, vals, &self.stands_by)) {
                Some(changed) => out.extend(changed.iter().map(|name| Write { fields: vec![*name], ..w.clone() })),
                None => out.push(w.clone()),
            }
        }
        out
    }
}

/// What a rule causes by itself.
fn caused_by(p: &Program, d: &RuleDecl) -> Vec<RuleId> {
    let mut out: Vec<RuleId> = d.retry.iter().filter_map(|x| x.exhausted.as_ref()).map(|x| x.rule).collect();
    if let Some(body) = d.body.expr() {
        walk_expr(p, body, &mut |x| match &x.kind {
            ExprKind::Call { callee: Callee::Rule(r), .. } | ExprKind::Start { task: r, .. } => out.push(*r),
            ExprKind::Emit { event, .. } => out.extend(p.event(*event).listeners.iter().map(|x| x.rule)),
            _ => {}
        });
    }
    out
}

/// What the body of a rule writes itself.
fn written_by(p: &Program, d: &RuleDecl, by: &StandsBy) -> Vec<Write> {
    let mut out = Vec::new();
    let Some(body) = d.body.expr() else { return out };
    let stores = Stores { p, params: &d.params, body, by };
    walk_expr(p, body, &mut |x| {
        if let ExprKind::Borrow { mutable: true, place } = &x.kind {
            out.extend(write(place, true));
        }
    });
    walk_stmts_in_expr(p, body, &mut |s| match &s.kind {
        StmtKind::Assign { place, value } => {
            let Some(x) = put(place) else { return };
            match stores.stored(place, value) {
                // `orders[n] = orders[n].with(status: Paid)`; `(orders.get(n) else NEW).with(..)` may put it there.
                Stored::There { changed, is_sure } => {
                    let of = |name: &Name| [&x.fields[..], &[*name]].concat();
                    out.extend(changed.iter().map(|name| Write { fields: of(name), ..x.clone() }));
                    if !is_sure {
                        out.push(Write { is_new: true, ..x });
                    }
                }
                Stored::Given(given) => out.push(Write { given: Some(given), ..x }),
                Stored::Another => out.push(x),
            }
        }
        // `m.insert(k, v)` is an entry, and `s.insert(v)` one more.
        StmtKind::Mutate { place, op, args } => {
            let is_one_more = *op == MutOp::Insert && args.len() == 1;
            out.extend(write(place, args.len() > 1).map(|x| Write { is_one_more, ..x }));
        }
        StmtKind::MemberCall { place, .. } => out.extend(write(place, true)),
        _ => {}
    });
    out
}

impl<'p> Try<'_, 'p> {
    /// The step `r` is given `vals`: whether one of them is another once the steps of this try are done.
    pub(super) fn is_given(&mut self, e: &Expr, r: RuleId, args: &'p Args, vals: &[Val]) {
        // Under a key the rest has to be the same too, a record with all its fields.
        let is_keyed = self.p.rule(r).idempotent.is_some();
        let is_record = |i: usize| {
            let arg = args.get(i).and_then(Option::as_ref);
            arg.is_some_and(|x| self.is_record(self.w.typed.ty(x)))
        };
        let moved_on = |i: usize, x: &Val| {
            let of_record = || self.own_value(Val::default(), x.spot.clone().filter(|_| is_keyed), e.span).hangs.own;
            x.hangs.own.or_else(of_record).or_else(|| x.hangs.pick.filter(|_| is_keyed && is_record(i)))
        };
        let Some((i, why)) = vals.iter().enumerate().find_map(|(i, x)| Some((i, moved_on(i, x)?))) else { return };
        let of = args.get(i).and_then(Option::as_ref).map_or(e.span, |x| x.span);
        self.moved_on(r, e.span, Why { at: self.at(of), ..why });
    }

    /// The step `r` at `at`, or the one that this is a part of, does something else in the next try for `why`.
    pub(super) fn moved_on(&mut self, r: RuleId, at: Span, why: Why) {
        let (rule, at) = self.step.unwrap_or((r, self.at(at)));
        if self.assumed == 0 {
            let is_needed = self.needed.contains(&why.what);
            self.again.push(Again { rule, at, why, does: Does::MovedOn { is_needed } });
        }
    }

    /// The step `rule` at `at` writes that. Of the last one of the task nobody asks, for nothing behind it fails; and the
    /// last one of a task that this one calls is not the last here.
    pub(super) fn wrote(&mut self, rule: RuleId, at: Span, writes: Vec<Write>, key: Option<&Hangs>) {
        // `@idempotent((n, attempt))` says itself that each try is another. In a run that each try begins anew the first
        // attempt is the first one again.
        let is_for_each = self.run.is_none() && key.and_then(|x| x.moves).is_some_and(|why| why.what == What::Attempt);
        let is_once = key.is_some() && !is_for_each;
        if !is_for_each {
            self.turns(rule, at, &writes);
        }
        let is_last = || Last { p: self.p, fails: self.w.fails }.is(self.p.rule(self.task), at);
        let top = self.calls.first().map(|x| x.0);
        if top.is_some() || !is_last() {
            if is_once {
                self.is_undone(rule, at, &writes);
            }
            self.wrote.push(Site { rule, at: top.unwrap_or(at), step: at, writes, is_once });
        }
        self.is_behind(at);
    }

    /// The next try does not do the step `rule` at `at` again, and may do one before it that writes at the same place.
    fn is_undone(&mut self, rule: RuleId, at: Span, writes: &[Write]) {
        let is_before = |x: &&Site| !x.is_once && x.writes.iter().any(|w| writes.iter().any(|of| w.undoes(of)));
        let Some(Site { rule: before, writes: by, .. }) = self.wrote.iter().find(is_before) else { return };
        let state = by.iter().find(|w| writes.iter().any(|of| w.undoes(of))).map(|w| w.state);
        if let Some(state) = state.filter(|_| self.assumed == 0) {
            let why = Why::may(What::State(state), self.at(at));
            self.again.push(Again { rule, at: why.at, why, does: Does::Undone(*before, state) });
        }
    }

    /// The step at `at` is done, and does not come again in this try.
    pub(super) fn is_behind(&mut self, at: Span) {
        if self.calls.is_empty() && self.loops == 0 && self.beside == 0 && !self.behind.contains(&at) {
            self.behind.push(at);
        }
    }

    /// The steps that were not done yet when `spot` was read.
    pub(super) fn later(&self, spot: &Spot) -> impl Iterator<Item = &Site> {
        let before = &self.behind[..spot.behind.min(self.behind.len())];
        self.sites.iter().filter(move |x| !before.contains(&x.at))
    }

    /// `val`, which a step stores as `e` says. A record that is stored whole has all its fields of when it was read: whether
    /// another step has written one since that is not given anew.
    pub(super) fn stored(&self, mut val: Val, e: &Expr) -> Val {
        let Some((why, (_, step))) = val.hangs.pick.zip(self.step).filter(|_| self.is_record(self.w.typed.ty(e)))
        else {
            return val;
        };
        let is_new = |w: &Write| val.changed.iter().flatten().any(|name| w.fields.first() == Some(name));
        let is_other = |spot: &Spot| {
            let mut others = self.later(spot).filter(|x| self.at(x.step) != step);
            others.any(|x| x.writes.iter().any(|w| w.touches(spot) && !is_new(w)))
        };
        if val.spot.as_ref().is_none_or(is_other) {
            val.hangs.own = Some(why);
        }
        val
    }

    /// `val`, a record: whether a step that is not done yet writes any field of it.
    pub(super) fn own_record(&self, mut val: Val, at: Span) -> Val {
        val.hangs.pick = self.own_value(Val::default(), val.spot.clone(), at).hangs.own;
        val
    }

    /// `val`, which was read at `spot`: whether a step writes there that is not done yet.
    pub(super) fn own_value(&self, mut val: Val, spot: Option<Spot>, at: Span) -> Val {
        let is_moved_on = |spot: &Spot| self.later(spot).any(|x| x.writes.iter().any(|w| w.touches(spot)));
        if let Some(spot) = spot.filter(is_moved_on) {
            let why = Why::may(What::State(spot.state), self.at(at));
            val.hangs.own = Some(why);
            self.read.borrow_mut().push((why.at, spot));
        }
        val
    }
}

/// What is assigned to `place`. An entry of an entry may be put there with others gone.
fn put(place: &Place) -> Option<Write> {
    let is_put = place.path.iter().filter(|x| is_index(x)).count() == 1 && place.path.last().is_some_and(is_index);
    write(place, false).map(|x| Write { is_put, ..x })
}

fn is_index(step: &PlaceStep) -> bool {
    matches!(step, PlaceStep::Index(_))
}

/// `is_entry` though the place does not name one.
fn write(place: &Place, is_entry: bool) -> Option<Write> {
    let fields = place.path.iter().filter_map(|x| if let PlaceStep::Field(name) = x { Some(*name) } else { None });
    let is_entry = is_entry || place.path.iter().any(is_index);
    Some(Write {
        state: place.state()?,
        fields: fields.collect(),
        is_entry,
        is_put: false,
        is_one_more: false,
        is_new: false,
        given: None,
    })
}
