//! What each declaration that holds something reads to hold it: a `fn`, a `const` or a rule that a check, a clause or a
//! claim names. Whoever changes one of these changes what is asked, and the text of whoever asks stays.

use super::about::{About, Known};
use spec_lang_check::effects::{Effects, infer};
use spec_lang_ident::Index;
use spec_lang_ir::refs::{Phase, Ref, RefKind, Target, refs_of, world_reads};
use spec_lang_ir::visit::{walk_block, walk_expr, walk_stmts_in_block};
use spec_lang_ir::{DeclRef, Expect, Expr, ExprKind, LawId, NameTarget, Program, StateId, StmtKind, TypeDef};
use spec_lang_syntax::Span;
use std::collections::{BTreeSet, HashMap};

/// What for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum By {
    /// To say what is asked: nothing that the program does comes to it.
    Check,
    /// To refuse: a clause that does, the claim of a type, an edge of a flow.
    Clause,
    /// To say what is asked, and the program uses it too.
    Shared,
    /// It is what a test, or a law without a trace, is there for, or the program uses it too.
    Subject,
}

/// The two sides of a comparison, by what each names.
type Sides = [BTreeSet<DeclRef>; 2];

pub(super) struct Helpers<'p> {
    pub(super) p: &'p Program,
    index: &'p Index,
    /// Of each `fn`.
    asks: Vec<Effects>,
    /// Of each rule.
    pub(super) effects: Vec<Effects>,
    /// What the program does without its checks comes to these.
    used: BTreeSet<DeclRef>,
    /// Something names these that is no check.
    named: BTreeSet<DeclRef>,
}

impl<'p> Helpers<'p> {
    pub(super) fn of(p: &'p Program, index: &'p Index) -> Self {
        let (asks, effects) = infer(p);
        let is_root = |d: &DeclRef| match d {
            // What a pretend answers is what a test says of the world outside.
            DeclRef::Law(_) | DeclRef::Test(_) | DeclRef::Const(_) | DeclRef::Type(_) | DeclRef::Pretend(_) => false,
            DeclRef::Fn(f) => !p.func(*f).triggers.is_empty(),
            // Without an `app` nothing says which rules are open. One that only reads is a question, as a `fn` is.
            DeclRef::Rule(r) => {
                let is_quiet = effects.get(r.index()).is_some_and(is_quiet);
                !p.rule(*r).triggers.is_empty() || p.apps.is_empty() && !is_quiet
            }
            _ => true,
        };
        let used = reached(p, p.own().filter(is_root).collect(), &|r| !is_check(r));
        let does = p.own().filter(|d| !matches!(d, DeclRef::Law(_) | DeclRef::Test(_) | DeclRef::Pretend(_)));
        let named = does.flat_map(|d| {
            refs_of(p, d).into_iter().filter(|r| !is_check(r)).filter_map(|r| declared(&r)).filter(move |to| *to != d)
        });
        let named = named.collect();
        Helpers { p, index, asks, effects, used, named }
    }

    /// What `d` reads to hold what it holds, and what for.
    pub(super) fn of_decl(&self, d: DeclRef) -> BTreeSet<(DeclRef, By)> {
        let refs = refs_of(self.p, d);
        let is_whole = matches!(d, DeclRef::Law(_) | DeclRef::Test(_) | DeclRef::Pretend(_));
        let of_notes = |are_checks: bool| -> BTreeSet<DeclRef> {
            let all = self.index.clauses(self.p, d).into_iter();
            all.filter(|c| ["post", "cases"].contains(&c.note.as_str()) == are_checks && c.note != "why")
                .flat_map(|c| self.in_span(c.span))
                .collect()
        };
        let mut asks: BTreeSet<DeclRef> =
            refs.iter().filter(|r| is_whole || is_check(r)).filter_map(declared).collect();
        let mut refuses = BTreeSet::new();
        match d {
            DeclRef::Law(_) | DeclRef::Test(_) | DeclRef::Pretend(_) => {}
            DeclRef::Flow(_) | DeclRef::State(_) | DeclRef::Type(_) => {
                refuses.extend(refs.iter().filter_map(declared));
                refuses.extend(self.said_by(d));
                self.values(d).iter().for_each(|e| refuses.retain(|x| !self.in_span(e.span).contains(x)));
            }
            _ => {
                asks.extend(of_notes(true));
                refuses.extend(of_notes(false));
                let is_first = |r: &&Ref| matches!(r.phase, Phase::Access | Phase::Guard);
                refuses.extend(refs.iter().filter(is_first).filter_map(declared));
            }
        }
        let mut out: BTreeSet<(DeclRef, By)> = self.read(refuses).into_iter().map(|x| (x, By::Clause)).collect();
        // A law of traces is about what the rules do, and each `fn` in it says what of that.
        let is_about = match d {
            DeclRef::Test(_) => true,
            DeclRef::Law(l) => self.p.law(l).trace().is_none(),
            _ => false,
        };
        if is_about {
            out.extend(self.of_values(d, asks));
        } else {
            out.extend(
                self.read(asks).into_iter().map(|x| (x, if self.used.contains(&x) { By::Shared } else { By::Check })),
            );
        }
        // What a law and a test are asked of.
        for x in self.asked_of(d).into_iter().filter(|x| !self.used.contains(x)) {
            out.remove(&(x, By::Subject));
            out.remove(&(x, By::Shared));
            out.insert((x, By::Check));
        }
        out.retain(|(x, _)| *x != d);
        out
    }

    /// The same of a test and of a law without a trace. What it calls may be what it is there for, and a program without an
    /// `app` does not say; what else it names says how much it asks, and by what it judges.
    ///
    /// What it holds something against, `f(n) <= CAP`, may be what the program goes by too: whoever changes that changes
    /// both.
    fn of_values(&self, d: DeclRef, asks: BTreeSet<DeclRef>) -> BTreeSet<(DeclRef, By)> {
        let About { subjects, judges, .. } = self.about(d);
        let others: BTreeSet<DeclRef> = asks.iter().filter(|x| !subjects.contains(x)).copied().collect();
        let subjects = self.read(subjects);
        let is_subject = |x: &DeclRef| self.used.contains(x) || self.p.apps.is_empty() && subjects.contains(x);
        let by = |x: DeclRef, where_so: By| (x, if is_subject(&x) { where_so } else { By::Check });
        let mut out: BTreeSet<(DeclRef, By)> = self.read(others).into_iter().map(|x| by(x, By::Shared)).collect();
        out.extend(subjects.iter().map(|x| by(*x, By::Subject)));
        // Without an `app` each rule is open, also one that only judges.
        out.extend(judges.into_iter().map(|x| (x, By::Check)));
        out
    }

    /// Whether a check only goes over the items of this list, and asks something of each.
    pub(super) fn goes_over(&self, check: DeclRef, list: DeclRef) -> bool {
        self.about(check).rounds.contains(&list)
    }

    fn about(&self, d: DeclRef) -> About {
        let is_open = |d: DeclRef| self.p.info(d).is_pub || self.named.contains(&d);
        About::of(self.p, d, Known { is_open: &is_open, is_quiet: &|d| !self.does_something(d) })
    }

    /// Whether it is a rule that somebody can tell afterwards from.
    pub(super) fn does_something(&self, d: DeclRef) -> bool {
        matches!(d, DeclRef::Rule(r) if !self.effects.get(r.index()).is_some_and(is_quiet))
    }

    fn effects_of(&self, d: DeclRef) -> Option<&Effects> {
        match d {
            DeclRef::Fn(f) => self.asks.get(f.index()),
            DeclRef::Rule(r) => self.effects.get(r.index()),
            _ => None,
        }
    }

    /// The states that a `fn` or a rule reads, by itself or in what it calls, and those that it writes.
    pub(super) fn reads(&self, d: DeclRef) -> BTreeSet<StateId> {
        self.effects_of(d).map(|e| e.reads.clone()).unwrap_or_default()
    }

    pub(super) fn written(&self, d: DeclRef) -> BTreeSet<StateId> {
        self.effects_of(d).map(|e| e.writes.clone()).unwrap_or_default()
    }

    /// Whether `d` may compare something.
    pub(super) fn is_compared(&self, d: DeclRef) -> bool {
        matches!(d, DeclRef::Law(_) | DeclRef::Test(_) | DeclRef::Fn(_) | DeclRef::Rule(_))
    }

    /// The constants and types that say what a law or a test draws; of which rules it draws traces its own text says.
    fn asked_of(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        let params = match d {
            DeclRef::Law(l) => &self.p.law(l).params,
            DeclRef::Test(t) => &self.p.test(t).params,
            _ => return BTreeSet::new(),
        };
        let named = params.iter().flat_map(|param| self.in_span(param.span));
        let is_drawn = |d: &DeclRef| match d {
            DeclRef::Const(_) => true,
            DeclRef::Type(t) => !matches!(self.p.ty(*t).def, TypeDef::Rules(_)),
            _ => false,
        };
        named.filter(is_drawn).collect()
    }

    /// What another meaning of `d` may come from: of a check what says what it asks, of all else what it comes to.
    pub(super) fn comes_from(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        match d {
            DeclRef::Law(_) | DeclRef::Test(_) => {
                self.of_decl(d).into_iter().filter(|(_, by)| *by != By::Subject).map(|(x, _)| x).collect()
            }
            _ => reached(self.p, vec![d], &|r| !is_check(r)),
        }
    }

    /// Whether what `from` does comes to `to`.
    pub(super) fn comes_to(&self, from: DeclRef, to: DeclRef) -> bool {
        from != to && reached(self.p, vec![from], &|r| !is_check(r)).contains(&to)
    }

    /// The comparisons in a law or a test, `price(n) == wanted(n)`; a name of a `let` stands for what its value names. A
    /// `@post` and a row of `@cases` compare what their declaration answers with all that they name.
    pub(super) fn compared(&self, d: DeclRef) -> Vec<Sides> {
        let mut sides = Vec::new();
        let mut lets = HashMap::new();
        match d {
            DeclRef::Law(l) => self.in_expr(&self.p.law(l).body, &lets, &mut sides),
            DeclRef::Test(t) => {
                let body = &self.p.test(t).body;
                walk_stmts_in_block(self.p, body, &mut |s| {
                    if let StmtKind::Let { value, .. } = &s.kind {
                        let bound = self.p.names_in(s.span).find_map(|n| match n.to {
                            NameTarget::Local(at) if at == n.span => Some(at),
                            _ => None,
                        });
                        let of = self.named(value.span, &lets);
                        lets.extend(bound.map(|at| (at, of)));
                    }
                });
                walk_stmts_in_block(self.p, body, &mut |s| {
                    if let StmtKind::Expect { subject, expect: Expect::Value(e) } = &s.kind {
                        sides.push([subject, e].map(|e| self.named(e.span, &lets)));
                    }
                });
                walk_block(self.p, body, &mut |e| self.of_expr(e, &lets, &mut sides));
            }
            _ => {
                let all = self.index.clauses(self.p, d).into_iter();
                let asks = all.filter(|c| ["post", "cases"].contains(&c.note.as_str()));
                sides.extend(asks.map(|c| [[d].into(), self.in_span(c.span)]));
            }
        }
        sides
    }

    fn in_expr(&self, e: &Expr, lets: &HashMap<Span, BTreeSet<DeclRef>>, out: &mut Vec<Sides>) {
        walk_expr(self.p, e, &mut |e| self.of_expr(e, lets, out));
    }

    fn of_expr(&self, e: &Expr, lets: &HashMap<Span, BTreeSet<DeclRef>>, out: &mut Vec<Sides>) {
        let ExprKind::Compare(first, rest) = &e.kind else { return };
        let all: Vec<&Expr> = std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x)).collect();
        // `a < b <= c` holds `a` against `c` too: a chain goes one way.
        for (i, a) in all.iter().enumerate() {
            out.extend(all[i + 1..].iter().map(|b| [a, b].map(|e| self.named(e.span, lets))));
        }
    }

    /// The states that a law reads and that the rules of its traces write, or those that they cause.
    pub(super) fn moved(&self, law: LawId) -> BTreeSet<StateId> {
        let sets = self.p.law(law).traces().map(|(_, set)| set);
        let rules = sets.flat_map(|set| set.rules.iter().copied().chain(self.p.caused_by(set)));
        let written: BTreeSet<StateId> =
            rules.filter_map(|r| self.effects.get(r.index())).flat_map(|e| e.writes.iter().copied()).collect();
        world_reads(self.p, DeclRef::Law(law)).intersection(&written).copied().collect()
    }

    /// What a state begins with and what a field is when nobody gives it: these claim nothing.
    fn values(&self, d: DeclRef) -> Vec<&'p Expr> {
        match d {
            DeclRef::State(s) => self.p.state(s).init.iter().collect(),
            DeclRef::Type(t) => match &self.p.ty(t).def {
                TypeDef::Record(fields) => fields.iter().filter_map(|x| x.default.as_ref()).collect(),
                TypeDef::Sum(all) => all.iter().flat_map(|v| &v.fields).filter_map(|x| x.default.as_ref()).collect(),
                TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// What the text of `d` names. A member that stands in a type is no word of the type: it holds something of its own.
    fn said_by(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        let is_member = |x: &DeclRef| matches!((d, self.p.info(*x).owner), (DeclRef::Type(t), Some(of)) if of == t);
        let members: Vec<Span> = self.p.own().filter(is_member).map(|x| self.p.info(x).span).collect();
        let is_own = |at: Span| !members.iter().any(|m| m.lo <= at.lo && at.hi <= m.hi);
        let names = self.p.names_in(self.p.info(d).span).filter(|n| is_own(n.span));
        names.filter_map(|n| if let NameTarget::Decl(d) = n.to { Some(d) } else { None }).collect()
    }

    fn in_span(&self, span: Span) -> BTreeSet<DeclRef> {
        self.p.names_in(span).filter_map(|n| if let NameTarget::Decl(d) = n.to { Some(d) } else { None }).collect()
    }

    fn named(&self, span: Span, lets: &HashMap<Span, BTreeSet<DeclRef>>) -> BTreeSet<DeclRef> {
        let mut out = self.in_span(span);
        for n in self.p.names_in(span) {
            if let NameTarget::Local(at) = n.to {
                out.extend(lets.get(&at).into_iter().flatten());
            }
        }
        out
    }

    /// Of these, and of what they come to, what gives a value. What a rule of the program does is the program's, whoever
    /// calls it, and a type, a state and a pretend hold something of their own.
    fn read(&self, first: BTreeSet<DeclRef>) -> BTreeSet<DeclRef> {
        let is_value = |d: &DeclRef| match d {
            DeclRef::Fn(_) | DeclRef::Const(_) => true,
            DeclRef::Rule(_) => !self.used.contains(d),
            _ => false,
        };
        let is_wanted =
            |r: &Ref| !is_check(r) && r.kind != RefKind::Traces && declared(r).is_some_and(|d| is_value(&d));
        reached(self.p, first.into_iter().filter(is_value).collect(), &is_wanted)
    }
}

/// Whether nobody can tell afterwards that it ran.
fn is_quiet(e: &Effects) -> bool {
    e.writes.is_empty() && e.world.is_empty() && e.emits.is_empty() && e.devices.is_empty()
}

/// Whether it is asked, and nothing that the program does.
pub(super) fn is_check(r: &Ref) -> bool {
    matches!(r.phase, Phase::Cases | Phase::Post)
}

pub(super) fn declared(r: &Ref) -> Option<DeclRef> {
    if let Target::Decl(d) = r.to { Some(d) } else { None }
}

/// All that `open` leads to over the references that are `wanted`, itself included.
pub(super) fn reached(p: &Program, mut open: Vec<DeclRef>, wanted: &dyn Fn(&Ref) -> bool) -> BTreeSet<DeclRef> {
    let mut seen = BTreeSet::new();
    while let Some(d) = open.pop() {
        if seen.insert(d) {
            open.extend(refs_of(p, d).iter().filter(|r| wanted(r)).filter_map(declared));
        }
    }
    seen
}
