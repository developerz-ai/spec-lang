//! A `fn` that reads a state, as one over the value of it. A law has worlds and reads no state, so it cannot ask the
//! first. It asks the second with the state of a world, `seen(w.orders, who)`, and everybody else with that of now.

use crate::text::type_in;
use spec_lang_diag::Edit;
use spec_lang_ir::refs::{Ref, Target, refs_of};
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// A `fn` that reads states, itself or through others.
#[derive(Debug)]
pub struct Over<'p> {
    p: &'p Program,
    of: FnId,
    home: ModuleId,
    /// Which states it reads, and which each `fn` does that it reads one through.
    reads: BTreeMap<FnId, BTreeSet<StateId>>,
    /// What each of them is called as a parameter.
    names: BTreeMap<StateId, String>,
    stays: bool,
    /// The one over the value that is there already and that it asks, with these states first.
    ready: Option<(FnId, Vec<StateId>)>,
}

/// By the file and where in it they begin and end: what is put before a word is beside what stands for the word.
type Edits = BTreeMap<(u32, u32, u32), Edit>;

/// What has the states where a law asks for something.
#[derive(Debug)]
pub enum Worlds {
    /// `w` of `t.states.all(w => ..)`.
    One(String),
    /// `s` of `t.steps.all(s => ..)`, which has two.
    Step(String),
}

impl Worlds {
    /// Of the place `at` in the body of a law.
    pub fn at(p: &Program, body: &Expr, at: Span) -> Option<Worlds> {
        let mut found = None;
        walk_expr(p, body, &mut |e| {
            let ExprKind::Method { recv, args, .. } = &e.kind else { return };
            let (ExprKind::Prop { name, .. }, [Arg { value: Expr { kind: ExprKind::Lambda(id), .. }, .. }]) =
                (&recv.kind, args.as_slice())
            else {
                return;
            };
            let lambda = p.lambda(*id);
            if !(lambda.span.file == at.file && lambda.span.lo <= at.lo && at.hi <= lambda.span.hi) {
                return;
            }
            let called = if lambda.head == lambda.span { "it" } else { p.snippet(lambda.head).trim() };
            match name.as_str() {
                "states" => found = Some(Worlds::One(called.to_string())),
                "steps" => found = Some(Worlds::Step(called.to_string())),
                _ => {}
            }
        });
        found
    }
}

impl<'p> Over<'p> {
    /// `None` for a `fn` that reads no state, and where what it reads is spread over modules.
    pub fn of(p: &'p Program, of: FnId) -> Option<Over<'p>> {
        let home = p.func(of).info.module;
        let all = reads(p, of, false);
        let stays = stays(p, &all);
        let reads = if stays { reads(p, of, true) } else { all };
        let states: BTreeSet<StateId> = reads.get(&of)?.clone();
        let is_here = |d: DeclRef| p.info(d).module == home && !p.is_part(d);
        if !states.iter().all(|s| is_here(DeclRef::State(*s))) || !reads.keys().all(|f| is_here(DeclRef::Fn(*f))) {
            return None;
        }
        let is_said = |name: &str| reads.keys().any(|f| has_word(p.snippet(p.func(*f).info.span), name));
        let name = |s: StateId| {
            let the = format!("the_{}", p.state(s).info.name);
            p.free_names(home, &the).find(|name| !is_said(name))
        };
        let names = states.into_iter().map(|s| Some((s, name(s)?))).collect::<Option<_>>()?;
        Some(Over { p, of, home, reads, names, stays, ready: ready(p, of) })
    }

    /// Both ways to ask it, for whoever wrote a law in the module `from` with the arguments `args`.
    pub fn says(&self, from: ModuleId, worlds: Option<&Worlds>, args: &str) -> Option<String> {
        let decl = self.p.func(self.of);
        let written = decl.params.iter().map(|x| self.p.snippet(x.span).to_string());
        let head: Vec<String> = self.params(self.of)?.into_iter().chain(written).collect();
        let known = self.p.name_in(from, DeclRef::Fn(self.of))?;
        let reads: Vec<String> = self.states(self.of).map(|s| format!("`{}`", self.p.state(s).info.name)).collect();
        let reads = format!("`{known}` reads {}, which a world has", reads.join(" and "));
        let own = self.name(self.of)?;
        let name = known.strip_suffix(decl.info.name.as_str()).map(|module| format!("{module}{own}"))?;
        let asked = |mut with: Vec<String>, args: &str| {
            with.extend(Some(args.to_string()).filter(|args| !args.is_empty()));
            format!("`{name}({})`", with.join(", "))
        };
        let in_a_world = |w: &str| asked(self.in_a_world(w), args);
        let here = match worlds {
            Some(Worlds::One(w)) => in_a_world(w),
            Some(Worlds::Step(s)) => {
                format!("{} or {}", in_a_world(&format!("{s}.before")), in_a_world(&format!("{s}.after")))
            }
            None => in_a_world("w"),
        };
        let hides =
            if self.has_hidden() { ". It sees every row there: an `@access` hides none from a law" } else { "" };
        if self.ready.is_some() {
            return Some(format!("{reads}, and asks `{own}` of the value: ask {here} here{hides}"));
        }
        let head = format!("`fn {own}({})`", head.join(", "));
        if self.stays {
            let says = format!("{reads}: ask {here} here, of a `fn` over the value, {head}");
            let is_asked_too = !self.has_hidden() && !has_tenants(self.p);
            let too = if is_asked_too { format!(", which `{known}` asks too") } else { String::new() };
            return Some(format!("{says}{too}{hides}"));
        }
        let rest: Vec<&str> = decl.params.iter().filter(|x| x.default.is_none()).map(|x| x.name.as_str()).collect();
        let named = |s| self.p.name_in(from, DeclRef::State(s));
        let now = asked(self.states(self.of).map(named).collect::<Option<_>>()?, &rest.join(", "));
        let them = if self.states(self.of).count() == 1 { "it" } else { "them" };
        Some(format!("{reads}: let it take {them}, {head}, and ask {here} here and {now} elsewhere"))
    }

    /// What the one over the value is called: like `f`, or beside it where `f` stays.
    pub(crate) fn name(&self, f: FnId) -> Option<String> {
        if let Some((ready, _)) = &self.ready {
            return Some(self.p.func(*ready).info.name.clone());
        }
        let name = &self.p.func(f).info.name;
        if self.stays { self.p.free_names(self.home, &format!("{name}_of")).next() } else { Some(name.clone()) }
    }

    /// What makes one over the value, and has the law ask it in the call at `at`. `None` where that may mean another world
    /// than one, or the text says more than an edit of this kind can follow.
    pub fn edits_in_a_law(&self, law: LawId, at: Span) -> Option<Vec<Edit>> {
        let mut edits = self.edits()?;
        if self.stays || self.ready.is_some() {
            let Worlds::One(w) = Worlds::at(self.p, &self.p.law(law).body, at)? else { return None };
            let (name, inside) = self.called(self.of, at)?;
            let first = given(self.p, inside, &self.in_a_world(&w)).text;
            edits.push(Edit { span: Span { hi: inside.hi, ..name }, text: format!("{}({first}", self.name(self.of)?) });
        }
        Some(edits)
    }

    /// Whether it sees fewer rows than there are when somebody asks it.
    fn has_hidden(&self) -> bool {
        let has_access = |f: &FnId| !self.p.func(*f).access.is_empty();
        has_access(&self.of) && self.states(self.of).any(|s| !self.p.state(s).access.is_empty())
    }

    /// The same without the call.
    pub fn edits(&self) -> Option<Vec<Edit>> {
        match &self.ready {
            _ if self.has_hidden() => None,
            Some(_) => Some(Vec::new()),
            None if self.stays => self.beside(),
            None => self.in_place(),
        }
    }

    /// Each `fn` stays and asks a new one behind it, which has its body and takes the states.
    fn beside(&self) -> Option<Vec<Edit>> {
        let p = self.p;
        if has_tenants(p) {
            return None;
        }
        let mut out = Vec::new();
        for f in self.reads.keys() {
            let decl = p.func(*f);
            let body = decl.body.expr().filter(|_| decl.generics.is_empty())?.span;
            let mut inner = self.inside(*f)?;
            let (from, to) = (behind_the_bracket(p, decl.info.name_span)?.lo, decl.info.span.hi);
            inner.retain(|e| from <= e.span.lo && e.span.hi <= to);
            let mut text = p.snippet(Span { lo: from, hi: to, ..body }).to_string();
            for e in inner.iter().rev() {
                text.replace_range((e.span.lo - from) as usize..(e.span.hi - from) as usize, &e.text);
            }
            let name = self.name(*f)?;
            let mut args = self.values(*f, |s| p.state(s).info.name.clone());
            args.extend(decl.params.iter().enumerate().map(|(i, x)| match i {
                0 => x.name.to_string(),
                _ => format!("{}: {}", x.name, x.name),
            }));
            // A block ends a declaration, and a call does not.
            let end = if p.snippet(Span { lo: body.hi, hi: to, ..body }).contains(';') { "" } else { ";" };
            out.push(Edit { span: body, text: format!("{name}({}){end}", args.join(", ")) });
            out.push(Edit { span: Span { lo: to, hi: to, ..body }, text: format!("\n\nfn {name}({text}") });
        }
        Some(out)
    }

    /// The edits in the text of `f` that make it one over the value.
    fn inside(&self, f: FnId) -> Option<Vec<Edit>> {
        let p = self.p;
        let at = behind_the_bracket(p, p.func(f).info.name_span)?;
        let mut edits = Edits::new();
        put(&mut edits, given(p, at, &self.params(f)?));
        let mut is_right = true;
        for e in parts(p, f, self.stays) {
            walk_expr(p, e, &mut |e| match &e.kind {
                ExprKind::State(s) if p.snippet(e.span) == p.state(*s).info.name => {
                    let text = self.names.get(s).cloned().unwrap_or_default();
                    put(&mut edits, Edit { span: e.span, text });
                }
                ExprKind::State(_) => is_right = false,
                _ => is_right &= self.call(e, |s| self.names.get(&s).cloned(), &mut edits),
            });
        }
        is_right.then(|| edits.into_values().collect())
    }

    /// Each `fn` takes the states it reads, and each call gives them.
    fn in_place(&self) -> Option<Vec<Edit>> {
        let p = self.p;
        let mut edits = Edits::new();
        for f in self.reads.keys() {
            self.inside(*f)?.into_iter().for_each(|e| put(&mut edits, e));
        }
        for d in p.own() {
            if matches!(d, DeclRef::Fn(f) if self.reads.contains_key(&f)) {
                continue;
            }
            let mut is_right = true;
            let mut one = |e: &Expr| {
                let before = edits.len();
                let value = |s: StateId| {
                    let name = &p.state(s).info.name;
                    match d {
                        DeclRef::Law(l) => match Worlds::at(p, &p.law(l).body, e.span)? {
                            Worlds::One(w) => Some(format!("{w}.{name}")),
                            Worlds::Step(_) => None,
                        },
                        _ => Some(name.clone()),
                    }
                };
                is_right &= self.call(e, value, &mut edits);
                is_right &= edits.len() == before || p.info(d).module == self.home;
            };
            exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut one));
            if let DeclRef::Test(t) = d {
                walk_block(p, &p.test(t).body, &mut one);
            }
            if !is_right {
                return None;
            }
        }
        Some(edits.into_values().collect())
    }

    /// The states of `world`, as the first arguments of it.
    pub(crate) fn in_a_world(&self, world: &str) -> Vec<String> {
        let states = self.ready.as_ref().map_or_else(|| self.states(self.of).collect(), |(_, states)| states.clone());
        states.into_iter().map(|s| format!("{world}.{}", self.p.state(s).info.name)).collect()
    }

    /// Give the call `e` its values where it is one of ours. False where that cannot be written.
    fn call(&self, e: &Expr, value: impl Fn(StateId) -> Option<String>, edits: &mut Edits) -> bool {
        let ExprKind::Call { callee: Callee::Fn(f), .. } = &e.kind else { return true };
        if !self.reads.contains_key(f) {
            return true;
        }
        let values: Option<Vec<String>> = self.states(*f).map(value).collect();
        let (Some(values), Some((name, at))) = (values, self.called(*f, e.span)) else { return false };
        if self.stays {
            let Some(new) = self.name(*f) else { return false };
            put(edits, Edit { span: name, text: new });
        }
        put(edits, given(self.p, at, &values));
        true
    }

    /// Where the name of `f` stands in the call of it at `at`, and where its arguments begin.
    fn called(&self, f: FnId, at: Span) -> Option<(Span, Span)> {
        let name = &self.p.func(f).info.name;
        let word = Span { hi: at.lo + len(name), ..at };
        let inside = behind_the_bracket(self.p, word).filter(|_| self.p.snippet(word) == *name)?;
        Some((word, inside))
    }

    fn states(&self, f: FnId) -> impl Iterator<Item = StateId> {
        self.reads.get(&f).into_iter().flatten().copied()
    }

    fn values(&self, f: FnId, value: impl Fn(StateId) -> String) -> Vec<String> {
        self.states(f).map(value).collect()
    }

    /// `the_orders: Map[OrderNo, Order]`.
    fn params(&self, f: FnId) -> Option<Vec<String>> {
        let one =
            |s: StateId| Some(format!("{}: {}", self.names.get(&s)?, type_in(self.p, self.home, &self.p.state(s).ty)?));
        self.states(f).map(one).collect()
    }
}

/// `seen_of` of `fn seen(who: Login) -> .. = seen_of(orders, who)`: what it asks of states and hands its parameters on to, under
/// the same names. What one may leave out of the first is the same where it is left out of the second.
fn ready(p: &Program, of: FnId) -> Option<(FnId, Vec<StateId>)> {
    let decl = p.func(of);
    let ExprKind::Call { callee: Callee::Fn(asked), args, .. } = &decl.body.expr()?.kind else { return None };
    let args: Vec<&Expr> = args.iter().flatten().collect();
    let state = |e: &&Expr| if let ExprKind::State(s) = e.kind { Some(s) } else { None };
    let states: Vec<StateId> = args.iter().map_while(state).collect();
    let is_param = |(e, x): (&&Expr, &Param)| matches!(&e.kind, ExprKind::Local(name) if *name == x.name);
    let (rest, theirs) = (args.get(states.len()..)?, p.func(*asked).params.get(states.len()..)?);
    let is_handed_on = rest.len() == decl.params.len() && rest.iter().zip(&decl.params).all(is_param);
    let has_names = theirs.iter().map(|x| &x.name).eq(decl.params.iter().map(|x| &x.name));
    let default = |x: &Param| x.default.as_ref().map(|e| p.snippet(e.span));
    let has_defaults = decl.params.iter().zip(theirs).all(|(x, y)| x.default.is_none() || default(x) == default(y));
    let is_here = p.func(*asked).info.module == decl.info.module;
    let is_same = is_here && is_handed_on && has_names && has_defaults;
    let is_ready = is_same && !states.is_empty() && reads(p, *asked, false).is_empty();
    is_ready.then_some((*asked, states))
}

/// Whether one of them has to stay as it is: its notes speak of its parameters, or something names it without a call, as
/// `@access(admin -> read)` does. So has each where rows have a tenant: they are the caller's where they are read.
fn stays(p: &Program, all: &BTreeMap<FnId, BTreeSet<StateId>>) -> bool {
    let is_bound = |f: &FnId| {
        let decl = p.func(*f);
        !(decl.cases.is_empty()
            && decl.generics.is_empty()
            && decl.access.is_empty()
            && decl.uses.is_empty()
            && decl.triggers.is_empty()
            && decl.memo.is_none())
    };
    let is_named = |d: DeclRef| {
        let calls = matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Test(_) | DeclRef::Law(_));
        let is_ours = |r: &Ref| matches!(r.to, Target::Decl(DeclRef::Fn(f)) if all.contains_key(&f));
        !calls && refs_of(p, d).iter().any(is_ours)
    };
    has_tenants(p) || all.keys().any(is_bound) || p.own().any(is_named)
}

/// The `fn`s that `of` reaches and that read a state, each with those it reads itself or through others.
fn reads(p: &Program, of: FnId, is_bare: bool) -> BTreeMap<FnId, BTreeSet<StateId>> {
    let mut states: BTreeMap<FnId, BTreeSet<StateId>> = BTreeMap::new();
    let mut calls: Vec<(FnId, FnId)> = Vec::new();
    let mut todo = vec![of];
    while let Some(f) = todo.pop() {
        if states.contains_key(&f) {
            continue;
        }
        let mut own = BTreeSet::new();
        for e in parts(p, f, is_bare) {
            walk_expr(p, e, &mut |e| match &e.kind {
                ExprKind::State(s) => own.extend([*s]),
                ExprKind::Call { callee: Callee::Fn(g), .. } => {
                    calls.push((f, *g));
                    todo.push(*g);
                }
                _ => {}
            });
        }
        states.insert(f, own);
    }
    loop {
        let before: usize = states.values().map(BTreeSet::len).sum();
        for (f, g) in &calls {
            let through = states.get(g).cloned().unwrap_or_default();
            states.entry(*f).or_default().extend(through);
        }
        if states.values().map(BTreeSet::len).sum::<usize>() == before {
            break;
        }
    }
    states.retain(|_, s| !s.is_empty());
    states
}

/// What the text of `f` asks: all of it, or without its notes where those stay with it.
fn parts(p: &Program, f: FnId, is_bare: bool) -> Vec<&Expr> {
    if !is_bare {
        return exprs_of(p, DeclRef::Fn(f));
    }
    let decl = p.func(f);
    decl.params.iter().filter_map(|x| x.default.as_ref()).chain(decl.body.expr()).collect()
}

/// Of rows of tenants only what is read in place is known to be the caller's.
fn has_tenants(p: &Program) -> bool {
    p.types.iter().any(|t| t.tenant.is_some())
}

/// What a kind or a default copies is written once.
fn put(edits: &mut Edits, edit: Edit) {
    edits.insert((edit.span.file.0, edit.span.lo, edit.span.hi), edit);
}

/// `first` before whatever stands behind the bracket that ends at `at`.
pub(crate) fn given(p: &Program, at: Span, first: &[String]) -> Edit {
    let rest = p.sources.get(at.file).and_then(|f| f.text.get(at.lo as usize..)).unwrap_or_default();
    let comma = if first.is_empty() || rest.trim_start().starts_with(')') { "" } else { ", " };
    Edit { span: at, text: format!("{}{comma}", first.join(", ")) }
}

/// The place behind the bracket that opens after `name`: `fn seen (` may have a space before it.
pub fn behind_the_bracket(p: &Program, name: Span) -> Option<Span> {
    let rest = p.sources.get(name.file)?.text.get(name.hi as usize..)?;
    let inside = rest.trim_start().strip_prefix('(')?;
    let at = name.hi + u32::try_from(rest.len() - inside.len()).ok()?;
    Some(Span { lo: at, hi: at, ..name })
}

/// What stands in the brackets of the call `e`, whose name ends where `name` does.
pub fn written_args(p: &Program, e: Span, name: Span) -> &str {
    let inside = behind_the_bracket(p, name).filter(|at| at.lo < e.hi).map(|at| p.snippet(Span { hi: e.hi, ..at }));
    inside.and_then(|x| x.strip_suffix(')')).unwrap_or_default().trim().trim_end_matches(',')
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == word)
}

fn len(text: &str) -> u32 {
    u32::try_from(text.len()).unwrap_or(u32::MAX)
}
