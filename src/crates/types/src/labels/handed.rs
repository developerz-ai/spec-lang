//! A value that goes too far inside of a library. Whoever reads the error cannot change the library and never saw it: the
//! mistake is what their program handed to it. It is told there, once for each argument, and the way through the library
//! is a note.
//!
//! **Limits.** Of a place in a library that several values reach by a function value, one way is followed: what else comes
//! there is told when the first is mended.

use super::Pass;
use super::body::Walk;
use super::flow::Flow;
use crate::divisor::params_of;
use spec_lang_diag::Diag;
use spec_lang_ir::{Args, DeclInfo, DeclRef, Expr, LabelSet, Param};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// What a body of the program gives to a library.
pub(super) struct Handed<'p> {
    /// The argument, or the call.
    at: Span,
    /// The labels of the value itself.
    flow: Flow,
    /// Those of what is in it.
    inside: Flow,
    to: DeclRef,
    /// `None` for what the call stands under: that the library is called tells of it.
    param: Option<&'p Param>,
}

/// What a function of a library gives to another one, as it is known in the first.
pub(super) struct Inner {
    of: DeclRef,
    flow: Flow,
    to: DeclRef,
    /// `None` for what the call stands under.
    param: Option<usize>,
}

/// Of a parameter, by its place, and of what a call stands under: whether the value itself is looked at, and whether what
/// is in it.
type Looks = BTreeMap<(DeclRef, Option<usize>), (bool, bool)>;

/// The arguments of a call, each with where it is written. `None` is one that is left out.
pub(super) type Given = Vec<Option<(Span, Flow)>>;

/// Without where they are.
pub(super) fn flows(given: &Given) -> Vec<Option<Flow>> {
    given.iter().map(|x| x.map(|(_, flow)| flow)).collect()
}

/// A place in a library where a value goes that has `set`, and the place does not say so.
pub(super) struct Leak {
    set: LabelSet,
    /// The declaration it is in, and the value as it is known there.
    of: DeclRef,
    flow: Flow,
    /// How the value came there, in [`crate::steps::Steps`].
    path: Option<usize>,
    there: Diag,
}

impl Leak {
    pub(super) fn is(&self, at: Span, what: &str) -> bool {
        self.there.span == Some(at) && self.there.message == what
    }
}

impl<'p> Pass<'p> {
    fn is_library(&self, info: &DeclInfo) -> bool {
        self.p.module(info.module).library.is_some()
    }

    /// Tells what is wrong in a library where the program can change it. What nothing of the program brought stays where
    /// it is.
    pub(super) fn blame_arguments(&mut self) {
        for leak in std::mem::take(&mut self.leaks) {
            let looks = self.looked_at(&leak);
            let mut told: Vec<Diag> = self.handed.iter().filter_map(|x| self.of_handed(x, &leak, &looks)).collect();
            if told.is_empty() {
                told.push(leak.there);
            }
            for d in told {
                if !self.errors.iter().any(|x| (x.span, &x.message) == (d.span, &d.message)) {
                    self.errors.push(d);
                }
            }
        }
    }

    /// The parameters of the library that `leak` is made of, and what of each: the value itself, `xs.size`, what is in it,
    /// `"{xs}"`, or both. Also those of a function that hands its own on, or calls another one on a condition made of them.
    fn looked_at(&self, leak: &Leak) -> Looks {
        let places = |of: DeclRef| (0..params_of(self.p, of).len()).map(Some).chain([None]);
        let mut out = Looks::new();
        let mut todo: Vec<_> = places(leak.of).map(|i| ((leak.of, i), leak.flow.looks_at(i))).collect();
        while let Some((place, more)) = todo.pop() {
            let known = out.get(&place).copied().unwrap_or_default();
            let now = (known.0 || more.0, known.1 || more.1);
            if now == known {
                continue;
            }
            out.insert(place, now);
            for x in self.inner.iter().filter(|x| (x.to, x.param) == place) {
                todo.extend(places(x.of).map(|i| {
                    let (own, held) = (x.flow.looks_at(i), x.flow.inside().looks_at(i));
                    ((x.of, i), (now.0 && own.0 || now.1 && held.0, now.0 && own.1 || now.1 && held.1))
                }));
            }
        }
        out
    }

    /// The error at `x`, where `leak` came of it.
    fn of_handed(&self, x: &Handed<'p>, leak: &Leak, looks: &Looks) -> Option<Diag> {
        let p = self.p;
        let (info, name) = (p.info(x.to), format!("`{}`", p.qualified(p.info(x.to))));
        let at = x.param.and_then(|param| params_of(p, x.to).iter().position(|other| other.span == param.span));
        let known = looks.get(&(x.to, at));
        let flow = match known {
            Some((itself, inside)) => {
                let of = |is: bool, flow: Flow| if is { flow } else { Flow::NONE };
                of(*itself, x.flow).join(of(*inside, x.inside))
            }
            None if x.param.is_some() => x.flow.join(x.inside),
            None => x.flow,
        };
        let set = flow.set().meet(leak.set);
        let (set, what) = match x.param {
            Some(param) => {
                let place = self.taken(param, info, &name);
                let set = set.without(place.says);
                (set, format!("a `{set}` value goes to {}, which is not `{set}`", place.name))
            }
            None => (set, format!("whether {name} is called tells of a `{set}` value")),
        };
        // A function value is given its arguments by nobody knows whom: there one way is followed.
        let is_on_the_way = || match x.param {
            Some(param) => self.steps.to(leak.path).iter().any(|(at, _)| *at == param.span),
            None => flow.path(set).is_some_and(|step| self.steps.passes(leak.path, step)),
        };
        if set.is_empty() || known.is_none() && !is_on_the_way() {
            return None;
        }
        let mut d = Diag::error("E-LABEL-FLOW", x.at, what);
        let takes = |x: &&Param| p.labels_of(&x.labels, &x.ty).meet(set) == set;
        let takes: Vec<String> = params_of(p, x.to).iter().filter(takes).map(|x| format!("`{}`", x.name)).collect();
        if x.param.is_some() && !takes.is_empty() {
            d = d.with_note(format!("a parameter of {name} that is `{set}`: {}", takes.join(", ")));
        }
        for (at, how) in self.steps.to(flow.path(set)) {
            d = d.with_note(format!("{how} ({})", p.location(at)));
        }
        let there = leak.there.span.map(|at| format!("in the library {} ({})", leak.there.message, p.location(at)));
        Some(there.into_iter().fold(d, Diag::with_note))
    }
}

impl<'p> Walk<'_, 'p> {
    /// Tells `d`, of a `flow` that has `set` too much. In a library that waits for what the program gives it.
    pub(super) fn says(&mut self, d: Diag, set: LabelSet, flow: Flow) {
        match self.decl.filter(|of| self.pass.is_library(self.pass.p.info(*of))) {
            Some(of) => {
                let path = self.pass.settled(self.decl, flow).path(set);
                self.pass.leaks.push(Leak { set, of, flow, path, there: d });
            }
            None => self.pass.errors.push(d),
        }
    }

    pub(super) fn argument(&mut self, x: &'p Expr) -> (Span, Flow) {
        (x.span, self.expr(x))
    }

    pub(super) fn arguments(&mut self, args: &'p Args) -> Given {
        args.iter().map(|a| a.as_ref().map(|x| self.argument(x))).collect()
    }

    /// What a call at `at` gives to `callee`. Where that leads from the program into a library, it is kept.
    pub(super) fn hands(&mut self, callee: DeclRef, given: &Given, at: Span) {
        let p = self.pass.p;
        if let Some(of) = self.decl.filter(|d| self.pass.is_library(p.info(*d))) {
            let given = given.iter().enumerate().filter_map(|(param, x)| x.map(|(_, flow)| (Some(param), flow)));
            let given = given.chain([(None, self.under)]);
            self.pass.inner.extend(given.filter(|_| self.pass.last).map(|(param, flow)| Inner {
                of,
                flow,
                to: callee,
                param,
            }));
            return;
        }
        if !self.pass.is_library(p.info(callee)) {
            return;
        }
        let name = p.qualified(p.info(callee));
        let how = || format!("whether `{name}` is called hangs on it");
        self.under = self.under.step(&mut self.pass.steps, at, how);
        if !self.pass.last {
            return;
        }
        let of_args =
            given.iter().zip(params_of(p, callee)).filter_map(|(x, param)| x.map(|(at, f)| (at, f, Some(param))));
        for (at, flow, param) in of_args.chain([(at, self.under, None)]).collect::<Vec<_>>() {
            let inside = self.pass.settled(self.decl, flow.inside());
            let flow = self.pass.settled(self.decl, flow);
            if !flow.set().join(inside.set()).is_empty() {
                self.pass.handed.push(Handed { at, flow, inside, to: callee, param });
            }
        }
    }
}
