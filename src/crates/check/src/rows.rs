//! `W-LINT-EVERY-ROW`: the `@access` of a state says who may read a row, and a rule gives them all to whoever calls. Only a
//! `fn` with an `@access` reads as its caller (`docs/idea/27-authorization.md`, Access on rows and fields).
//!
//! It begins at each door: a rule that the outside or another module may call, a `fn` without an `@access` that the outside
//! asks. From there each value is followed for what it may hold of such a state, all of its rows or the one by a key that
//! the door was given, through what is called, up to what goes out: the reply, the data of an error, what a rule does outside
//! (`out.line`). A program without such a state costs a look at its states.
//!
//! What is asked settles the row by the key that was asked about ([`Term`]), on the ways through a body that come to the
//! question ([`Walk::branch`]). What goes out waits until its way ends ([`Here::ends`]), for a rule comes through whole or not
//! at all: it may still be asked. A question settles what went out before it only where one of its answers may fail.
//!
//! What it does not say, for one warning too few is better than a false one:
//!
//! * a count, a sum or a condition over the rows, any arithmetic, and the keys alone;
//! * rows of which a condition asks the caller and the row at once, however it compares them, or who the owner is, whoever
//!   gives the name: `it.owner == by`;
//! * rows where it is settled who calls: by one of the roles with `read`, or by anything else that is asked of the caller but
//!   that they are there or own a row of it. Whether the state names that role is not asked;
//! * one row that is written on the way that gives it, for whoever may not write it finds none; one of which the `@access` asks
//!   anything; one by a key that is made of the caller, that is stored somewhere, or that is a `Token`; and one that a rule
//!   without a `by` gives to another module, for it cannot ask, and whoever calls it is asked instead;
//! * what a timer or a listener does, what goes into another state or an event, and what a task sends.

use crate::access::CALLER;
use crate::fails::Fails;
use crate::repeat::{StandsBy, stands_by};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::visit::{inside, walk_block, walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, Typed};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::{replace, take};

pub(crate) fn rows(p: &Program, typed: &Typed) -> Vec<Diag> {
    let states: Vec<Guarded> = (0..).map(StateId).zip(&p.states).filter_map(|(id, s)| Guarded::of(p, id, s)).collect();
    if states.is_empty() {
        return Vec::new();
    }
    let (reach, stands_by, fails) = (reach(p, &states), keys(p), Fails::of(p, typed));
    let mut found: Vec<(At, DeclRef)> = Vec::new();
    for d in p.own().filter(|d| reach.contains(d) && is_door(p, *d)) {
        let mut walk = Walk {
            p,
            typed,
            states: &states,
            reach: &reach,
            stands_by: &stands_by,
            fails: &fails,
            known: BTreeMap::new(),
            under_way: Vec::new(),
            tried: 0,
            here: Here::default(),
            in_access: false,
        };
        walk.enter(d);
        for at in walk.here.sent {
            let own = |d: DeclRef| at.is_in(p.info(d).span);
            let is_same = |had: &At| had.state == at.state && had.span() == at.span();
            match found.iter_mut().find(|(had, _)| is_same(had)) {
                Some((_, by)) if own(d) => *by = d,
                Some(_) => {}
                None => found.push((at, d)),
            }
        }
    }
    let said = |(at, d): (At, DeclRef)| states.iter().find(|s| s.id == at.state).map(|s| s.say(p, at, d));
    found.into_iter().filter_map(said).collect()
}

/// A state with an `@access`, and who may read all of it.
struct Guarded {
    id: StateId,
    /// The field of a row that says whose it is.
    owner: Option<(TypeId, u32)>,
    /// The subjects with `read` that are asked of the caller alone.
    roles: BTreeSet<FnId>,
    /// What these ask, as written: a rule may say the same without the name.
    asks: BTreeSet<String>,
}

impl Guarded {
    fn of(p: &Program, id: StateId, s: &StateDecl) -> Option<Guarded> {
        let of = |g: &RowGrant| if let Who::Subject(by) = g.who { (!by.takes_row).then_some(by.f) } else { None };
        let roles: BTreeSet<FnId> = s.access.iter().filter(|g| g.ops.read).filter_map(of).collect();
        let bodies = || roles.iter().filter_map(|f| p.func(*f).body.expr());
        let is_closed = !s.access.is_empty() && !bodies().any(|e| matches!(e.kind, ExprKind::Bool(true)));
        let asks = bodies().map(|e| p.snippet(e.span).to_string()).collect();
        let field = s.access.iter().find_map(|g| if let Who::Field(i) = g.who { Some(i) } else { None });
        let owner = field.and_then(|i| if let Ty::Named(t, _) = p.row_of(&s.ty)? { Some((t, i)) } else { None });
        is_closed.then_some(Guarded { id, owner, roles, asks })
    }

    fn say(&self, p: &Program, at: At, door: DeclRef) -> Diag {
        let s = p.state(self.id);
        let (state, info) = (&s.info.name, p.info(door));
        let what = if at.one.is_some() {
            format!(
                "`{}` gives `{}` to whoever says the key, and nothing asks whose it is",
                info.name,
                p.snippet(at.span())
            )
        } else {
            format!("every row of `{state}` is read here, and `{}` gives them to whoever calls", info.name)
        };
        let clause = s.access.first().map_or("", |g| p.snippet(g.span));
        let more = if s.access.len() > 1 { ", .." } else { "" };
        let who = if matches!(door, DeclRef::Rule(_)) { "a rule" } else { "a `fn` without one" };
        let owner = self.owner.and_then(|(t, i)| match &p.ty(t).def {
            TypeDef::Record(fields) => fields.get(i as usize).map(|f| &f.name),
            _ => None,
        });
        let role = self.roles.iter().next().map(|f| &p.func(*f).info.name);
        let mut ways = Vec::new();
        if at.one.is_some() {
            let row = self.key_of(p, at).map_or_else(|| format!("{state}[..]"), |_| p.snippet(at.span()).to_string());
            let whose = owner.map_or_else(|| "..".to_string(), |f| format!("{row}.{f} == {CALLER}"));
            let who = if params(p, door).iter().any(|x| x.name == CALLER) {
                ""
            } else {
                "take who calls, a first parameter `by`, and "
            };
            ways.push(format!("{who}ask it first, `@access({whose})`: for anybody else there is none, `NotFound`"));
        }
        ways.push("ask a `fn` that has an `@access`".to_string());
        if !at.one.is_some() {
            ways.extend(owner.map(|f| format!("leave the others out, `.filter(it.{f} == {CALLER})`")));
        }
        ways.push(match role {
            Some(role) => format!("let in only who may read them all, `@access({role}({CALLER}))`"),
            None => format!("name in the `@access` of `{state}` who may read them all, and let in only them"),
        });
        let edit = if at.one.is_some() { self.edit(p, at, door) } else { None };
        let d = Diag::warning("W-LINT-EVERY-ROW", at.span(), what)
            .with_decl(p.qualified(info))
            .with_note(format!(
                "`@access({clause}{more})` hides rows only in a `fn` with an `@access`: {who} reads them all"
            ))
            .with_note(ways.join("; or "));
        edit.into_iter().fold(d, |d, edit| d.with_alternative("only whoever it is of", vec![edit]))
    }

    /// The `no` of `orders[no]`, where the state is read by its name, which stands in an `@access` too.
    fn key_of<'p>(&self, p: &'p Program, at: At) -> Option<&'p str> {
        let (of, key) = p.snippet(at.span()).strip_suffix(']')?.split_once('[')?;
        (of.rsplit('.').next() == Some(p.state(self.id).info.name.as_str())).then_some(key)
    }

    /// Asks the owner in the `@access` of the door: where the door itself reads the row by one of its parameters, and `by` is
    /// what the row has there.
    fn edit(&self, p: &Program, at: At, door: DeclRef) -> Option<Edit> {
        let (t, i) = self.owner?;
        let TypeDef::Record(fields) = &p.ty(t).def else { return None };
        let owner = fields.get(i as usize)?;
        let params = params(p, door);
        let access: &[Guard] = if let DeclRef::Rule(r) = door { &p.rule(r).access } else { &[] };
        let (row, info, key) = (p.snippet(at.span()), p.info(door), self.key_of(p, at)?);
        let is_plain = at.is_in(info.span) && params.iter().any(|x| x.name == key);
        if !is_plain || !params.iter().any(|x| x.name == CALLER && x.ty == owner.ty) {
            return None;
        }
        let asks = format!("{row}.{} == {CALLER}", owner.name);
        let edit = |lo: u32, hi: u32, text: String| Some(Edit { span: Span::new(info.span.file, lo, hi), text });
        match access {
            [] => edit(info.span.lo, info.span.lo, format!("@access({asks})\n")),
            [g] => match &g.cond.kind {
                ExprKind::Bool(true) => edit(g.cond.span.lo, g.cond.span.hi, asks),
                ExprKind::Binary(BinOp::Or | BinOp::Implies, ..) => None,
                _ => edit(g.cond.span.hi, g.cond.span.hi, format!(" and {asks}")),
            },
            _ => None,
        }
    }
}

/// The declarations that read one of the states, by themselves or by what they call.
fn reach(p: &Program, states: &[Guarded]) -> BTreeSet<DeclRef> {
    let mut callers: BTreeMap<DeclRef, Vec<DeclRef>> = BTreeMap::new();
    let (mut out, mut todo) = (BTreeSet::new(), Vec::new());
    for d in p.own().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_))) {
        for r in refs_of(p, d) {
            match r.to {
                Target::Decl(DeclRef::State(s)) if r.kind == RefKind::Reads && states.iter().any(|x| x.id == s) => {
                    if out.insert(d) {
                        todo.push(d);
                    }
                }
                Target::Decl(to @ (DeclRef::Fn(_) | DeclRef::Rule(_))) => callers.entry(to).or_default().push(d),
                _ => {}
            }
        }
    }
    while let Some(d) = todo.pop() {
        for by in callers.get(&d).into_iter().flatten() {
            if out.insert(*by) {
                todo.push(*by);
            }
        }
    }
    out
}

/// The fields by which the rows of each state stand, where a rule puts one there: of a state that nobody fills it is so of
/// every field, and says nothing.
fn keys(p: &Program) -> StandsBy {
    let (mut out, mut filled) = (stands_by(p), BTreeSet::new());
    for body in p.rules.iter().filter_map(|r| r.body.expr()) {
        walk_stmts_in_expr(p, body, &mut |s| {
            if let StmtKind::Assign { place, .. } = &s.kind
                && matches!(place.path[..], [PlaceStep::Index(_)])
            {
                filled.extend(place.state());
            }
        });
    }
    out.retain(|state, _| filled.contains(state));
    out
}

fn params(p: &Program, d: DeclRef) -> &[Param] {
    match d {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        _ => &[],
    }
}

/// Whether somebody calls `d` who is not asked about rows: from outside, or, a rule, from another module. A timer and an
/// event call for nobody.
fn is_door(p: &Program, d: DeclRef) -> bool {
    let info = p.info(d);
    if p.module(info.module).library.is_some() {
        return false;
    }
    match d {
        DeclRef::Rule(_) => p.door(d).is_some() || info.is_pub && p.triggers(d).is_empty(),
        DeclRef::Fn(f) => p.func(f).access.is_empty() && p.door(d).is_some(),
        _ => false,
    }
}

/// What a value is, by its text and what stands behind the names in it: two keys with one term are the same key.
type Term = u64;

fn term_of(x: impl Hash) -> Term {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

/// Of what is called `name` from `at` on.
fn named(name: &Name, at: Span) -> Term {
    term_of((name, at.file, at.lo))
}

/// What each item of the list `of` is, where something is settled of all of them.
fn each(of: Term) -> Term {
    term_of(("each", of))
}

/// The rows of a state as a whole, or the one by a key that somebody gave.
type Rows = (StateId, Option<Term>);

/// What is settled on both of two ways. Whoever may read all may read one.
fn on_both(a: &BTreeSet<Rows>, b: &BTreeSet<Rows>) -> BTreeSet<Rows> {
    let is_in = |x: &Rows, of: &BTreeSet<Rows>| of.contains(x) || of.contains(&(x.0, None));
    a.iter().filter(|x| is_in(x, b)).chain(b.iter().filter(|x| is_in(x, a))).copied().collect()
}

/// Where they are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct At {
    state: StateId,
    one: Option<Term>,
    file: spec_lang_syntax::FileId,
    lo: u32,
    hi: u32,
}

impl At {
    fn new((state, one): Rows, at: Span) -> At {
        At { state, one, file: at.file, lo: at.lo, hi: at.hi }
    }

    /// Whoever may read all may read one.
    fn is_among(self, settled: &BTreeSet<Rows>) -> bool {
        settled.contains(&(self.state, None)) || settled.contains(&(self.state, self.one))
    }

    fn is_in(self, of: Span) -> bool {
        self.file == of.file && of.lo <= self.lo && self.hi <= of.hi
    }

    fn span(self) -> Span {
        Span::new(self.file, self.lo, self.hi)
    }
}

/// What a value may be made of.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Flow {
    /// Rows, or something of them.
    rows: BTreeSet<At>,
    /// Keys: with one the row is at hand.
    keys: BTreeSet<At>,
    /// Who calls.
    caller: bool,
    /// What else the door was given.
    given: bool,
    /// The states of which somebody was asked for the row by each key that is in it.
    vouched: BTreeSet<StateId>,
    term: Option<Term>,
}

impl Flow {
    fn and(mut self, more: Flow) -> Flow {
        self.add(&more);
        self
    }

    fn add(&mut self, more: &Flow) {
        self.rows.extend(&more.rows);
        self.keys.extend(&more.keys);
        self.caller |= more.caller;
        self.vouched = match (self.given, more.given) {
            (true, true) => self.vouched.intersection(&more.vouched).copied().collect(),
            (true, false) => take(&mut self.vouched),
            _ => more.vouched.clone(),
        };
        self.given |= more.given;
        self.term = None;
    }

    /// Of a number or a condition: whom it is about. Whoever asked about `no` has not asked about `no + 1`.
    fn told(self) -> Flow {
        Flow { caller: self.caller, given: self.given, ..Flow::default() }
    }

    fn keys_of(self) -> Flow {
        Flow { keys: self.keys.into_iter().chain(self.rows).collect(), rows: BTreeSet::new(), term: None, ..self }
    }

    fn without(mut self, settled: &BTreeSet<Rows>) -> Flow {
        self.rows.retain(|at| !at.is_among(settled));
        self.keys.retain(|at| !at.is_among(settled));
        self
    }

    fn of(&self) -> BTreeSet<Rows> {
        self.rows.iter().chain(&self.keys).map(|at| (at.state, at.one)).collect()
    }
}

/// One call under way, on one of the ways through its body.
#[derive(Clone, Debug, Default)]
struct Here {
    names: BTreeMap<Name, Flow>,
    /// Of which it is settled that the caller may read what is read from here on.
    asked: BTreeSet<Rows>,
    /// Whether there is a caller, who is asked about each row that is written.
    is_called: bool,
    /// All that was looked at since somebody emptied it.
    seen: Flow,
    reply: Flow,
    /// What goes out when this way comes to its end. Until then it may still be asked, for a rule comes through whole or not at
    /// all.
    pending: BTreeSet<At>,
    /// What went out on the ways that have ended, and what the data of an error says.
    sent: BTreeSet<At>,
    refused: BTreeSet<At>,
    /// What is settled on each way that has ended.
    ended: Option<BTreeSet<Rows>>,
}

impl Here {
    /// This way ends here, and what it has done is done.
    fn ends(&mut self) {
        let pending = take(&mut self.pending);
        self.sent.extend(pending.into_iter().filter(|at| !at.is_among(&self.asked)));
        self.ended = Some(match self.ended.take() {
            Some(had) => on_both(&had, &self.asked),
            None => self.asked.clone(),
        });
    }

    /// What was settled behind it is settled for what stood before it too.
    fn settle(&mut self) {
        self.pending.retain(|at| !at.is_among(&self.asked));
    }
}

/// One side of a branch.
#[derive(Clone, Copy)]
enum Side<'p> {
    Value(&'p Expr),
    Block(&'p Block),
    Nothing,
}

/// A call: of what, with what, and what was settled before it.
type Call = (DeclRef, Vec<Flow>, BTreeSet<Rows>, bool);

/// What a call replies, sends and is refused with, and what is settled once it has come through.
type Came = (Flow, BTreeSet<At>, BTreeSet<At>, BTreeSet<Rows>);

struct Walk<'p> {
    p: &'p Program,
    typed: &'p Typed,
    states: &'p [Guarded],
    reach: &'p BTreeSet<DeclRef>,
    stands_by: &'p StandsBy,
    fails: &'p Fails<'p>,
    /// One under way is here with nothing, so that a recursion ends.
    known: BTreeMap<Call, Came>,
    under_way: Vec<DeclRef>,
    /// So many questions around this one are tried without what they settle.
    tried: usize,
    here: Here,
    /// While an `@access` is read, which asks who may have the row, whatever it asks of it. A guard asks whether it is time.
    in_access: bool,
}

impl<'p> Walk<'p> {
    /// The call from outside.
    fn enter(&mut self, d: DeclRef) {
        let params = params(self.p, d);
        let is_asked = self.p.door(d).is_some() || params.iter().any(|x| x.name == CALLER);
        let mut args = Vec::new();
        for x in params {
            let (caller, term) = (x.name == CALLER, term_of(("door", x.name)));
            args.push(Flow { caller, given: is_asked && !caller, term: Some(term), ..Flow::default() });
        }
        let reply = self.run(d, args);
        self.here.ends();
        self.here.sent.extend(reply.rows);
        let refused = take(&mut self.here.refused);
        self.here.sent.extend(refused);
    }

    fn run(&mut self, d: DeclRef, mut args: Vec<Flow>) -> Flow {
        let holds_rows = args.iter().any(|x| !x.rows.is_empty() || !x.keys.is_empty());
        let of = args.iter().cloned().fold(Flow::default(), Flow::and).told();
        // It reads as its caller, or nothing of these at all.
        if matches!(d, DeclRef::Fn(f) if !self.p.func(f).access.is_empty()) || !holds_rows && !self.reach.contains(&d) {
            return of;
        }
        // The key of each further turn, `chain(no - 1)`, is one key: there is no end of them.
        if self.under_way.contains(&d) {
            (0..).zip(&mut args).for_each(|(i, x): (usize, _)| x.term = Some(term_of(("again", d, i))));
        }
        let is_called = self.here.is_called || params(self.p, d).iter().any(|x| x.name == CALLER);
        let call = (d, args, self.here.asked.clone(), is_called);
        if let Some((reply, sent, refused, settled)) = self.known.get(&call) {
            self.here.pending.extend(sent);
            self.here.refused.extend(refused);
            self.here.asked.extend(settled);
            return reply.clone();
        }
        self.known.insert(call.clone(), Default::default());
        self.under_way.push(d);
        let names = params(self.p, d).iter().map(|x| x.name).zip(call.1.iter().cloned()).collect();
        let inner = Here { names, asked: call.2.clone(), is_called, ..Here::default() };
        let outer = replace(&mut self.here, inner);
        let (access, pre, guards, body): (&[Guard], &[Contract], &[Guard], &Body) = match d {
            DeclRef::Rule(r) => {
                let r = self.p.rule(r);
                (&r.access, &r.pre, &r.guards, &r.body)
            }
            DeclRef::Fn(f) => (&[], &self.p.func(f).pre, &[], &self.p.func(f).body),
            _ => (&[], &[], &[], &Body::Declared),
        };
        access.iter().for_each(|g| self.asks(&g.cond, None, true));
        pre.iter().for_each(|c| self.asks(&c.cond, None, false));
        guards.iter().for_each(|g| self.asks(&g.cond, Some(&g.error), false));
        if let Body::Define(e) = body {
            let is_over = if let ExprKind::Block(b) = &e.kind {
                self.block(b)
            } else {
                let value = self.expr(e);
                self.here.reply.add(&value);
                false
            };
            if !is_over {
                self.here.ends();
            }
        }
        self.under_way.pop();
        let Here { reply, sent, refused, asked, ended, .. } = replace(&mut self.here, outer);
        let settled = ended.unwrap_or(asked);
        self.here.pending.extend(&sent);
        self.here.refused.extend(&refused);
        self.here.asked.extend(&settled);
        self.known.insert(call, (reply.clone(), sent, refused, settled));
        reply
    }

    /// What is asked before the body: whoever comes through has what it settles, and whoever does not hears what the error
    /// says.
    fn asks(&mut self, cond: &'p Expr, error: Option<&'p Failure>, in_access: bool) {
        self.expr(cond);
        let outer = replace(&mut self.in_access, in_access);
        let (settled, refused) = (self.role(cond, true, 0), self.role(cond, false, 0));
        self.in_access = outer;
        if let Some(error) = error {
            self.within(refused, |w| w.refuses(error));
        }
        self.here.asked.extend(settled);
    }

    /// The data of an error goes to whoever is refused.
    fn refuses(&mut self, error: &'p Failure) -> Flow {
        let data = self.all(error.args.iter().flatten());
        self.here.refused.extend(&data.rows);
        Flow::default()
    }

    /// What `e` is, as far as it is the same wherever it is written: what a state holds, a rule replies or the outside says is
    /// not, and is known by its place.
    fn term(&self, e: &Expr) -> Term {
        let name = |here: &Here, name: &Name| here.names.get(name).and_then(|x| x.term);
        if let ExprKind::Local(local) | ExprKind::Take { name: local, .. } = &e.kind
            && let Some(term) = name(&self.here, local)
        {
            return term;
        }
        let (mut names, mut is_fixed) = (Vec::new(), true);
        walk_expr(self.p, e, &mut |x| match &x.kind {
            ExprKind::Local(local) => names.push(name(&self.here, local)),
            ExprKind::State(_)
            | ExprKind::EffectRead(_)
            | ExprKind::Call { callee: Callee::Rule(_) | Callee::Effect(_), .. } => is_fixed = false,
            _ => {}
        });
        let place = if is_fixed { None } else { Some((e.span.file, e.span.lo)) };
        term_of((self.p.snippet(e.span), names, place))
    }

    /// The states of which it is settled that the caller may have the row by the key `term`.
    fn vouched(&self, term: Term) -> BTreeSet<StateId> {
        self.here.asked.iter().filter(|x| x.1 == Some(term)).map(|x| x.0).collect()
    }

    /// What the names are that a lambda has for its items.
    fn items(&self, f: &Expr) -> Vec<Term> {
        let ExprKind::Lambda(id) = &f.kind else { return Vec::new() };
        let lambda = self.p.lambda(*id);
        lambda.params.iter().map(|x| named(x, lambda.head)).collect()
    }

    /// One item of `of`, a name for which stands at `at`.
    fn item_of(&self, of: &Flow, name: &Name, at: Span) -> Flow {
        let term = named(name, at);
        let mut item = Flow { term: Some(term), ..of.clone() };
        if let Some(list) = of.term {
            let each = each(list);
            item.vouched.extend(self.vouched(each));
        }
        item
    }

    /// A row that the caller may not write is `Missing`, and one that the call has made is theirs.
    fn asked_to_write(&mut self, s: &'p Stmt) {
        let (place, args): (&'p Place, &'p [Expr]) = match &s.kind {
            StmtKind::Assign { place, .. } | StmtKind::MemberCall { place, .. } => (place, &[]),
            StmtKind::Mutate { place, args, .. } => (place, args),
            _ => return,
        };
        let is_made = matches!((&s.kind, &place.path[..]), (StmtKind::Assign { .. }, [PlaceStep::Index(_)]));
        // `orders[no].paid = true`, `orders.remove(no)`.
        let key = match (place.path.first(), args) {
            (Some(PlaceStep::Index(key)), _) => Some(key),
            (None, [key, ..]) => Some(key),
            _ => None,
        };
        let state = place.state().filter(|_| is_made || self.here.is_called);
        if let (Some(state), Some(key)) = (state, key) {
            let term = self.term(key);
            self.here.asked.insert((state, Some(term)));
        }
    }

    /// What the caller may read where `e` is `holds`: all rows, for it is settled who they are, or the one that `e` asks about.
    fn role(&mut self, e: &'p Expr, holds: bool, depth: usize) -> BTreeSet<Rows> {
        let all = |w: &Self| w.states.iter().map(|s| (s.id, None)).collect::<BTreeSet<Rows>>();
        match &e.kind {
            // Nobody comes there.
            ExprKind::Bool(is) => return if *is == holds { BTreeSet::new() } else { all(self) },
            ExprKind::Unary(UnOp::Not, x) => return self.role(x, !holds, depth),
            ExprKind::Else { value, .. } => return self.role(value, holds, depth),
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), l, r) => {
                let (of_l, of_r) = (self.role(l, holds, depth), self.role(r, holds, depth));
                if (*op == BinOp::And) == holds {
                    return of_l.into_iter().chain(of_r).collect();
                }
                // Theirs, or one that everybody may see: `orders[no].owner == by or orders[no].open`.
                let mut out = on_both(&of_l, &of_r);
                for (xs, other) in [(of_l, r), (of_r, l)] {
                    if xs.iter().any(|x| x.1.is_some() && !out.contains(x)) {
                        let looked_at = self.look_at(other).1.of();
                        out.extend(xs.into_iter().filter(|x| x.1.is_some() && looked_at.contains(x)));
                    }
                }
                return out;
            }
            _ => {}
        }
        let (flow, seen) = self.look_at(e);
        // `nos.all(orders[it].owner == by)` asks about each of them.
        let (mut of_each, mut own) = (None, Vec::new());
        if let ExprKind::Method { recv, name, args } = &e.kind
            && let ("all", [f]) = (name.as_str(), &args[..])
        {
            let list = self.term(recv);
            of_each = Some(each(list));
            own = self.items(&f.value);
        }
        let mut row = seen.of();
        row.retain(|x| x.1.is_some() && (seen.caller || self.in_access));
        let row: BTreeSet<Rows> = row
            .into_iter()
            .map(|(s, of)| (s, if of.is_some_and(|t| own.contains(&t)) { of_each } else { of }))
            .collect();
        if !flow.caller {
            let is_so = match &e.kind {
                ExprKind::Compare(_, rest) if matches!(rest[..], [(CmpOp::Eq | CmpOp::Ne, _)]) => {
                    (rest[0].0 == CmpOp::Ne) != holds
                }
                _ => holds,
            };
            return if is_so { row } else { BTreeSet::new() };
        }
        let is_settled = match &e.kind {
            ExprKind::Compare(l, rest) => match &rest[..] {
                // That they are there, or that somebody is.
                [(CmpOp::In, xs)] if self.is_caller(l) && matches!(self.typed.ty(xs), Some(Type::Map(..))) => false,
                [(_, r)] if is_none(self.p, l) || is_none(self.p, r) => false,
                [(op, r)] if self.is_caller(l) || self.is_caller(r) => (*op == CmpOp::Ne) != holds,
                _ => true,
            },
            ExprKind::Is { value, .. } => !self.is_caller(value),
            ExprKind::Call { callee: Callee::Fn(f), args, .. } => match self.p.func(*f).body.expr() {
                Some(body) if depth < 8 && !matches!(body.kind, ExprKind::Block(_) | ExprKind::Match { .. }) => {
                    let named = self.states.iter().filter(|s| holds && s.roles.contains(f)).map(|s| (s.id, None));
                    // Who calls and the row: whatever it says of the two, it is asked.
                    let named: BTreeSet<Rows> = named.chain(row.into_iter().filter(|_| holds)).collect();
                    // What it is made of, by the names that it has there.
                    let mut given = Vec::new();
                    for x in args.iter() {
                        let of = |x: &'p Expr| Flow { term: Some(self.term(x)), ..self.look_at(x).0 };
                        given.push(x.as_ref().map_or_else(Flow::default, of));
                    }
                    let names = self.p.func(*f).params.iter().map(|x| x.name).zip(given).collect();
                    let outer = replace(&mut self.here.names, names);
                    let made_of = self.role(body, holds, depth + 1);
                    self.here.names = outer;
                    return named.into_iter().chain(made_of).collect();
                }
                _ => holds,
            },
            _ => holds,
        };
        if is_settled {
            // Whoever may have one row has no more to do with the others: `orders[no].owner == by`. With the same key they may
            // have what other states hold by it.
            if row.is_empty() {
                let mut out = all(self);
                seen.of().iter().for_each(|(s, _)| {
                    out.remove(&(*s, None));
                });
                return out;
            }
            let states: Vec<StateId> = self.states.iter().map(|s| s.id).collect();
            let of_key = |x: &Rows| states.iter().map(|s| (*s, x.1)).collect::<Vec<_>>();
            return row.iter().flat_map(of_key).chain(row.iter().copied()).collect();
        }
        let text = self.p.snippet(e.span);
        let named = self.states.iter().filter(|s| holds && s.asks.contains(text)).map(|s| (s.id, None));
        let is_so = !matches!(&e.kind, ExprKind::Compare(_, rest) if matches!(rest[..], [(CmpOp::Eq | CmpOp::Ne, _)]));
        named.chain(row.into_iter().filter(|_| is_so)).collect()
    }

    /// Whether `e` is the caller by a name, and nothing that is known of them.
    fn is_caller(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Local(name) if self.here.names.get(name).is_some_and(|x| x.caller))
    }

    /// The states of whose rows `e` is the owner, `o.owner`.
    fn owned(&self, e: &Expr) -> BTreeSet<StateId> {
        let Some(Member::Field { ty, index }) = self.typed.member(e) else { return BTreeSet::new() };
        self.states.iter().filter(|s| s.owner == Some((*ty, *index))).map(|s| s.id).collect()
    }

    /// What `e` is made of, and all that is looked at in it. Nothing of what it does stays.
    fn look_at(&mut self, e: &'p Expr) -> (Flow, Flow) {
        let before = self.here.clone();
        self.here.seen = Flow::default();
        let flow = self.expr(e);
        (flow, replace(&mut self.here, before).seen)
    }

    /// Looks at a condition: what is settled where it holds, and where it does not.
    fn cond(&mut self, e: &'p Expr) -> [BTreeSet<Rows>; 2] {
        let mut both = self.asks_both(|w| {
            w.expr(e);
        });
        // Of one row it is known on which side it is theirs.
        both.retain(|x| x.1.is_none());
        [true, false].map(|holds| both.iter().copied().chain(self.role(e, holds, 0)).collect())
    }

    /// The rows of which `look` asks something, where it asks something of the caller too.
    fn asks_both(&mut self, look: impl FnOnce(&mut Self)) -> BTreeSet<Rows> {
        let before = take(&mut self.here.seen);
        look(self);
        let both = if self.here.seen.caller { self.here.seen.of() } else { BTreeSet::new() };
        self.here.seen.add(&before);
        both
    }

    fn all(&mut self, xs: impl IntoIterator<Item = &'p Expr>) -> Flow {
        xs.into_iter().fold(Flow::default(), |all, x| all.and(self.expr(x)))
    }

    fn look(&mut self, flow: Flow) -> Flow {
        let flow = flow.without(&self.here.asked);
        self.here.seen.add(&flow);
        flow
    }

    fn expr(&mut self, e: &'p Expr) -> Flow {
        match &e.kind {
            ExprKind::Local(name) | ExprKind::Take { name, .. } => {
                let mut flow = self.here.names.get(name).cloned().unwrap_or_default();
                // Whose it is that the key names has been asked.
                if let Some(term) = flow.term.filter(|_| flow.given) {
                    flow.vouched.extend(self.vouched(term));
                    self.here.seen.caller |= !flow.vouched.is_empty();
                }
                self.look(flow)
            }
            ExprKind::State(s) => {
                let is_one = self.states.iter().any(|x| x.id == *s);
                let rows = is_one.then(|| At::new((*s, None), e.span)).into_iter().collect();
                self.look(Flow { rows, ..Flow::default() })
            }
            ExprKind::Call { callee, args, .. } => {
                let given = self.args(args);
                let of = |given: Vec<Flow>| given.into_iter().fold(Flow::default(), Flow::and);
                match callee {
                    Callee::Fn(f) => self.run(DeclRef::Fn(*f), given),
                    Callee::Rule(r) => self.run(DeclRef::Rule(*r), given),
                    Callee::Record(_) | Callee::Variant(..) => of(given),
                    Callee::Effect(op) => {
                        let given = of(given);
                        if self.p.effect_op(*op).is_some_and(|op| op.kind == OpKind::Rule) {
                            self.here.pending.extend(&given.rows);
                        }
                        given.told()
                    }
                    Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => of(given).keys_of(),
                }
            }
            ExprKind::Start { task, args } => {
                let given = self.args(args);
                self.run(DeclRef::Rule(*task), given);
                Flow::default()
            }
            ExprKind::Fail(f) => self.refuses(f),
            ExprKind::Method { recv, name, args } => self.member(e, recv, name, args),
            ExprKind::Prop { recv, name } => self.member(e, recv, name, &[]),
            ExprKind::Index { recv, key } => self.entry(e, recv, key),
            // It goes on where this has failed too, so nothing of it is settled.
            ExprKind::TryCall(x) => self.within(BTreeSet::new(), |w| w.expr(x)),
            ExprKind::Else { value, fallback } => {
                let of = self.within(BTreeSet::new(), |w| w.expr(value));
                of.and(self.expr(fallback))
            }
            ExprKind::Lambda(id) => match &self.p.lambda(*id).body {
                LambdaBody::Expr(x) => self.expr(x),
                LambdaBody::Block(b) => self.value(b),
            },
            ExprKind::Block(b) => self.value(b),
            ExprKind::Unary(..) => self.parts(e).told(),
            ExprKind::Binary(op, ..) => {
                let is_joined = *op == BinOp::Add && !self.typed.ty(e).is_some_and(is_number);
                let flow = self.parts(e);
                if is_joined { flow } else { flow.told() }
            }
            ExprKind::Compare(l, rest) => {
                let of = self.parts(e).told();
                // Whoever gives the name: `it.owner == user`.
                if std::iter::once(&**l).chain(rest.iter().map(|(_, r)| r)).any(|x| !self.owned(x).is_empty()) {
                    self.here.seen.caller = true;
                }
                of
            }
            ExprKind::Is { value, pattern, .. } => {
                let of = self.expr(value);
                self.bind(pattern, &of);
                of.told()
            }
            ExprKind::If { cond, then, els } => {
                let [holds, fails] = self.cond(cond);
                self.branch(e.span, vec![(holds, Side::Value(then)), (fails, Side::Value(els))]).0
            }
            ExprKind::Match { scrutinee, arms } => {
                let both = self.scrutinee(scrutinee, arms.iter().map(|a| &a.pattern));
                self.branch(e.span, arms.iter().map(|a| (both.clone(), Side::Value(&a.value))).collect()).0
            }
            _ => self.parts(e),
        }
    }

    /// Each argument, with what it is.
    fn args(&mut self, args: &'p Args) -> Vec<Flow> {
        let mut out = Vec::new();
        for x in args.iter() {
            out.push(x.as_ref().map_or_else(Flow::default, |x| Flow { term: Some(self.term(x)), ..self.expr(x) }));
        }
        out
    }

    /// Looks at what a `match` is about: what is settled in its arms.
    fn scrutinee(&mut self, e: &'p Expr, arms: impl Iterator<Item = &'p Pattern>) -> BTreeSet<Rows> {
        let mut of = Flow::default();
        let mut both = self.asks_both(|w| {
            of = Flow { term: Some(w.term(e)), ..w.expr(e) };
            arms.for_each(|a| w.bind(a, &of));
        });
        // `match users[by].role`.
        if of.caller && !self.is_caller(e) {
            both.extend(self.states.iter().map(|s| (s.id, None)));
        }
        both
    }

    /// The sides of a branch, each with what is settled there because the branch came to it. Whether every way ends in it.
    fn branch(&mut self, at: Span, mut sides: Vec<(BTreeSet<Rows>, Side<'p>)>) -> (Flow, bool) {
        let claimed = sides.iter().map(|x| x.0.clone()).reduce(|a, b| on_both(&a, &b));
        let mut claimed = claimed.unwrap_or_default();
        claimed.retain(|x| !self.here.asked.contains(x));
        // A question that is answered the same on every side is none: `match users[by].role { Staff => all; Shopper => all; }`.
        // Each side is tried for that, and so are those in it, but not for ever: every question in a question doubles the work.
        let mut left_without = BTreeSet::new();
        // What went out before, and goes out still on a way through a side: where no side fails, whatever the answer is. It is
        // over there, or waits for what stands behind.
        let (mut gone, mut waits): (BTreeSet<At>, BTreeSet<At>) = Default::default();
        if !claimed.is_empty() && self.tried < 3 {
            self.tried += 1;
            let told = self.here.pending.clone();
            let may_fail = told.is_empty() || sides.iter().any(|x| self.may_fail(x.1));
            let mut on_all: Option<BTreeSet<Rows>> = None;
            for (settled, side) in &sides {
                let before = self.here.clone();
                self.here.asked.extend(settled.difference(&claimed));
                self.here.reply = Flow::default();
                (self.here.sent, self.here.refused) = Default::default();
                let (flow, ends) = self.side(*side);
                let Here { reply, pending, sent, asked, .. } = replace(&mut self.here, before);
                if !may_fail {
                    gone.extend(sent.intersection(&told));
                    waits.extend(pending.intersection(&told).filter(|at| !ends && !at.is_among(&asked)));
                }
                let of_side = pending.union(&sent).filter(|at| !told.contains(at));
                let gives = flow.rows.iter().chain(&reply.rows).chain(of_side);
                let gives: BTreeSet<Rows> = gives.map(|at| (at.state, at.one)).collect();
                if ends {
                    left_without.extend(claimed.difference(&gives).copied());
                }
                on_all = Some(on_all.map_or(gives.clone(), |all| all.intersection(&gives).copied().collect()));
            }
            self.tried -= 1;
            let on_all = on_all.unwrap_or_default();
            claimed.retain(|x| !on_all.contains(x));
            sides.iter_mut().for_each(|x| x.0.retain(|x| !on_all.contains(x)));
        }
        let here = &self.here;
        let before = (here.names.clone(), here.asked.clone(), here.pending.clone());
        let (mut flow, mut went_on, has_sides) = (Flow::default(), Vec::new(), !sides.is_empty());
        for (settled, side) in sides {
            // The rest is of all ways together.
            (self.here.names, self.here.asked, self.here.pending) = before.clone();
            self.here.asked.extend(settled);
            let (of, ends) = self.side(side);
            flow.add(&of);
            if !ends {
                self.here.settle();
                let here = &mut self.here;
                went_on.push((take(&mut here.names), take(&mut here.asked), take(&mut here.pending)));
            }
        }
        let is_over = went_on.is_empty() && has_sides;
        let mut ways = went_on.into_iter();
        if let Some(first) = ways.next() {
            (self.here.names, self.here.asked, self.here.pending) = first;
            for (names, asked, pending) in ways {
                self.join(names, at);
                self.here.asked = on_both(&self.here.asked, &asked);
                self.here.pending.extend(pending);
            }
            // Behind it stands whoever came through. Where nobody left without the rows, the question has settled nothing.
            self.here.asked.retain(|x| !claimed.contains(x) || left_without.contains(x));
        }
        // Of these nobody was asked, though each way that has ended was told an answer.
        if let Some(ended) = &mut self.here.ended {
            ended.retain(|x| !claimed.contains(x) || !gone.iter().any(|at| at.is_among(&BTreeSet::from([*x]))));
        }
        self.here.sent.extend(gone);
        self.here.pending.extend(waits);
        (flow, is_over)
    }

    /// Whether something in `side` may fail, and then nothing has gone out.
    fn may_fail(&self, side: Side<'p>) -> bool {
        let mut out = false;
        let mut look = |x: &'p Expr| out |= self.fails.may(x);
        match side {
            Side::Value(e) => walk_expr(self.p, e, &mut look),
            Side::Block(b) => walk_block(self.p, b, &mut look),
            Side::Nothing => {}
        }
        out
    }

    fn side(&mut self, side: Side<'p>) -> (Flow, bool) {
        match side {
            Side::Value(e) => {
                let fails = |e: &Expr| matches!(e.kind, ExprKind::Fail(_));
                let is_fail = |s: &Stmt| matches!(&s.kind, StmtKind::Expr(e) if fails(e));
                let ends = fails(e) || matches!(&e.kind, ExprKind::Block(b) if b.stmts.iter().any(is_fail));
                (self.expr(e), ends)
            }
            Side::Block(b) => (Flow::default(), self.block(b)),
            Side::Nothing => (Flow::default(), false),
        }
    }

    /// Of all that `e` is made of.
    fn parts(&mut self, e: &'p Expr) -> Flow {
        let mut xs = Vec::new();
        inside(self.p, e, &mut |x| xs.push(x));
        self.all(xs)
    }

    fn within(&mut self, settled: BTreeSet<Rows>, go: impl FnOnce(&mut Self) -> Flow) -> Flow {
        let before = self.here.asked.clone();
        self.here.asked.extend(settled);
        let flow = go(self);
        self.here.asked = before;
        flow
    }

    /// A block as a value: what it returns.
    fn value(&mut self, b: &'p Block) -> Flow {
        let outer = take(&mut self.here.reply);
        self.block(b);
        replace(&mut self.here.reply, outer)
    }

    /// `e`, one of what `recv` holds by its key. Whoever has all keys has all rows, and whoever may say any key has any row. A
    /// `Token` is no such key: who has one was given it.
    fn entry(&mut self, e: &'p Expr, recv: &'p Expr, key: &'p Expr) -> Flow {
        // What is asked of the key is not asked of the row.
        let seen = self.here.seen.clone();
        let (by, term) = (self.expr(key), self.term(key));
        let of = self.expr(recv);
        if !matches!(self.typed.ty(recv), Some(Type::Map(..))) {
            return of;
        }
        self.here.seen = seen;
        let mut rows: BTreeSet<At> =
            by.keys.iter().chain(&by.rows).filter(|at| of.rows.iter().any(|x| x.state == at.state)).copied().collect();
        // The state itself, or whatever holds its rows by their keys: `let copy = orders;`.
        let states: BTreeSet<StateId> = of.rows.iter().filter(|at| at.one.is_none()).map(|at| at.state).collect();
        let is_open = !by.caller && !matches!(self.typed.ty(key), Some(Type::Token));
        for s in states {
            if by.vouched.contains(&s) || self.vouched(term).contains(&s) {
                rows.retain(|at| at.state != s);
            } else if is_open && by.given && !rows.iter().any(|at| at.state == s) {
                rows.insert(At::new((s, Some(term)), e.span));
            }
        }
        // What one row holds is of that row, by whatever key: `orders[no].lines[i]`.
        if is_open {
            rows.extend(of.rows.iter().filter(|at| at.one.is_some()));
        }
        self.look(Flow { rows, caller: by.caller || of.caller, ..Flow::default() })
    }

    /// Whether the field `name` of a row of `state` is what it stands by: every rule that puts one there says so, or it is an
    /// id of what the key is an id of. That it is called `id` says nothing.
    fn is_the_key(&self, state: StateId, ty: TypeId, name: &Name) -> bool {
        let held = &self.p.state(state).ty;
        let (Ty::Map(key, _), Some(Ty::Named(row, _))) = (held, self.p.row_of(held)) else { return false };
        let TypeDef::Record(fields) = &self.p.ty(ty).def else { return false };
        let is_id = fields.iter().any(|f| f.name == *name && matches!(f.ty, Ty::Id(_)) && f.ty == **key);
        row == ty && (is_id || self.stands_by.get(&state).is_some_and(|held| held.contains(name)))
    }

    fn member(&mut self, e: &'p Expr, recv: &'p Expr, name: &Name, args: &'p [Arg]) -> Flow {
        let head = match self.typed.member(e) {
            Some(Member::Decl(d @ (DeclRef::Fn(_) | DeclRef::Rule(_)))) => {
                let given = std::iter::once(recv).chain(args.iter().map(|a| &a.value)).map(|x| self.expr(x)).collect();
                return self.run(*d, given);
            }
            Some(Member::Field { ty, .. }) => {
                let of = self.expr(recv);
                let is_key = *ty == self.p.core.ids.entry && name.as_str() == "key";
                // The key of one row is what somebody gave.
                let is_given = |at: &At| at.one.is_some() && self.is_the_key(at.state, *ty, name);
                let is_key = is_key || !of.rows.is_empty() && of.rows.iter().all(is_given);
                return if is_key { of.keys_of() } else { of };
            }
            Some(Member::Core(head)) => *head,
            _ => return self.parts(e),
        };
        if let (CoreHead::Map, "get", [key]) = (head, name.as_str(), args) {
            return self.entry(e, recv, &key.value);
        }
        let of = Flow { term: Some(self.term(recv)), ..self.expr(recv) };
        match name.as_str() {
            "keys" | "size" => of.keys_of(),
            "filter" | "find" => {
                let mut kept = of.clone();
                for a in args {
                    let both = self.asks_both(|w| {
                        w.item(&a.value, std::slice::from_ref(&of));
                    });
                    let settled = self.role_in(&a.value);
                    kept = kept.without(&both).without(&settled);
                    // `nos.filter(orders[it].owner == by)`.
                    let own = self.items(&a.value);
                    kept.vouched.extend(settled.iter().filter(|x| x.1.is_some_and(|t| own.contains(&t))).map(|x| x.0));
                }
                Flow { term: None, ..kept }
            }
            "map" | "flat_map" => {
                args.iter().fold(Flow::default(), |all, a| all.and(self.item(&a.value, std::slice::from_ref(&of))))
            }
            "fold" => {
                let mut start = Flow::default();
                for a in args {
                    start = if matches!(a.value.kind, ExprKind::Lambda(_)) {
                        let once = self.item(&a.value, &[start.clone(), of.clone()]);
                        start.clone().and(self.item(&a.value, &[start.and(once), of.clone()]))
                    } else {
                        start.and(self.expr(&a.value))
                    };
                }
                if self.typed.ty(e).is_some_and(is_number) { start.told() } else { start }
            }
            _ => {
                let mut more = Flow::default();
                for a in args {
                    let x = self.item(&a.value, std::slice::from_ref(&of));
                    if !matches!(a.value.kind, ExprKind::Lambda(_)) {
                        more.add(&x);
                    }
                }
                let is_told = self.typed.ty(e).is_some_and(is_number) || matches!(self.typed.ty(e), Some(Type::Bool));
                if is_told { of.and(more).told() } else { of.and(more) }
            }
        }
    }

    /// The states whose rows a filter by the role leaves to nobody else: `filter(staff(by))`.
    fn role_in(&mut self, f: &'p Expr) -> BTreeSet<Rows> {
        let ExprKind::Lambda(id) = &f.kind else { return BTreeSet::new() };
        if let LambdaBody::Expr(x) = &self.p.lambda(*id).body { self.role(x, true, 0) } else { BTreeSet::new() }
    }

    /// `f` of values made of `of`; what is no lambda is a value itself.
    fn item(&mut self, f: &'p Expr, of: &[Flow]) -> Flow {
        if let ExprKind::Lambda(id) = &f.kind {
            let lambda = self.p.lambda(*id);
            for (i, x) in lambda.params.iter().enumerate() {
                // One value for several names is a tuple, taken apart.
                let of = of.get(i).or(of.last()).cloned().unwrap_or_default();
                let item = self.item_of(&of, x, lambda.head);
                self.here.names.insert(*x, item);
            }
        }
        self.expr(f)
    }

    fn bind(&mut self, pattern: &'p Pattern, of: &Flow) {
        match pattern {
            Pattern::Bind(name, at) => {
                let term = named(name, *at);
                self.here.names.insert(*name, Flow { term: Some(term), ..of.clone() });
            }
            Pattern::Value(e) => {
                self.expr(e);
            }
            Pattern::Tuple(all, _) => all.iter().for_each(|x| self.bind(x, of)),
            Pattern::Variant { args, .. }
            | Pattern::Record { args, .. }
            | Pattern::Failure { args, .. }
            | Pattern::Call { args, .. } => args.iter().for_each(|x| self.bind(&x.pattern, of)),
            Pattern::Wild | Pattern::Range { .. } => {}
        }
    }

    /// Whether what stands behind it is never come to. Neither is what stands in it behind such a statement.
    fn block(&mut self, b: &'p Block) -> bool {
        b.stmts.iter().any(|s| self.stmt(s))
    }

    fn stmt(&mut self, s: &'p Stmt) -> bool {
        self.asked_to_write(s);
        match &s.kind {
            StmtKind::Let { name, value, .. } => {
                let of = Flow { term: Some(self.term(value)), ..self.expr(value) };
                self.here.names.insert(*name, of);
            }
            StmtKind::Assign { place, value } => {
                let of = Flow { term: Some(self.term(value)), ..self.expr(value) };
                self.write(place, of, place.path.is_empty());
            }
            StmtKind::Mutate { place, args, .. } => {
                let of = self.all(args);
                self.write(place, of, false);
            }
            StmtKind::MemberCall { place, args, .. } => {
                let of = self.all(args.iter().map(|a| &a.value));
                self.write(place, of, false);
            }
            StmtKind::Expr(e) => {
                self.expr(e);
                return matches!(e.kind, ExprKind::Fail(_));
            }
            StmtKind::Return(e) => {
                let of = e.as_ref().map_or_else(Flow::default, |e| self.expr(e));
                self.here.reply.add(&of);
                self.here.ends();
                return true;
            }
            StmtKind::Assert(e) => {
                self.expr(e);
            }
            StmtKind::For { var, iter, body } => {
                let of = Flow { term: Some(self.term(iter)), ..self.expr(iter) };
                let item = self.item_of(&of, var, iter.span);
                let own = self.again(s.span, |w| {
                    w.here.names.insert(*var, item.clone());
                    w.block(body)
                });
                // `for no in nos { if orders[no].owner != by { fail NotFound; } }`.
                let each = of.term.map(each);
                self.here.asked.extend(own.into_iter().filter(|x| x.1 == item.term).map(|x| (x.0, each)));
            }
            StmtKind::While { cond, body } => {
                self.again(s.span, |w| {
                    let [holds, _] = w.cond(cond);
                    w.here.asked.extend(holds);
                    w.block(body)
                });
            }
            StmtKind::If { cond, then, els } => {
                let [holds, fails] = self.cond(cond);
                let els = els.as_ref().map_or(Side::Nothing, Side::Block);
                return self.branch(s.span, vec![(holds, Side::Block(then)), (fails, els)]).1;
            }
            StmtKind::Match { scrutinee, arms } => {
                let both = self.scrutinee(scrutinee, arms.iter().map(|a| &a.pattern));
                return self.branch(s.span, arms.iter().map(|a| (both.clone(), Side::Block(&a.body))).collect()).1;
            }
            StmtKind::Expect { subject, .. } => {
                self.expr(subject);
            }
        }
        false
    }

    /// The body of a loop, until a turn of it brings nothing new. What a turn settles is settled in that turn; it is what this
    /// gives, where a turn comes to its end.
    fn again(&mut self, at: Span, mut turn: impl FnMut(&mut Self) -> bool) -> BTreeSet<Rows> {
        loop {
            let (names, asked, pending) = (self.here.names.clone(), self.here.asked.clone(), self.here.pending.clone());
            let ends = turn(self);
            self.here.settle();
            let settled = replace(&mut self.here.asked, asked);
            if ends {
                (self.here.names, self.here.pending) = (names, pending);
                return BTreeSet::new();
            }
            self.here.names.retain(|name, _| names.contains_key(name));
            self.join(names.clone(), at);
            self.here.pending.extend(pending);
            if self.here.names == names {
                return settled;
            }
        }
    }

    /// What the names hold where two ways meet, at `at`.
    fn join(&mut self, other: BTreeMap<Name, Flow>, at: Span) {
        for (name, of) in other {
            // What only one of them has is a name inside it.
            if let Some(had) = self.here.names.get_mut(&name).filter(|had| **had != of) {
                // It is one or the other, and from here on one thing.
                let term = if had.term == of.term { of.term } else { Some(named(&name, at)) };
                had.add(&of);
                had.term = term;
            }
        }
    }

    /// A `var` holds what is written to it. What goes into a state is there for whoever reads that.
    fn write(&mut self, place: &'p Place, of: Flow, whole: bool) {
        for step in &place.path {
            if let PlaceStep::Index(e) = step {
                self.expr(e);
            }
        }
        if let PlaceRoot::Local { name, .. } = &place.root {
            let term = named(name, place.span);
            let had = self.here.names.entry(*name).or_default();
            if whole {
                *had = of;
            } else {
                had.add(&of);
                had.term = Some(term);
            }
        }
    }
}

fn is_none(p: &Program, e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Variant { .. }) && p.snippet(e.span) == "none"
}

fn is_number(t: &Type) -> bool {
    matches!(t, Type::Int(_) | Type::Word(_) | Type::Decimal(..) | Type::Float(_) | Type::Time)
}
