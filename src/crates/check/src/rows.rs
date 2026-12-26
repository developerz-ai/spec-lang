//! `W-LINT-EVERY-ROW`: the `@access` of a state says who may read a row, and a rule gives them all to whoever calls. Only a
//! `fn` with an `@access` reads as its caller (`docs/idea/27-authorization.md`, Access on rows and fields).
//!
//! It begins at each door: a rule that the outside or another module may call, a `fn` without an `@access` that the outside
//! asks. From there each value is followed for what it may hold of such a state, all of its rows or the one by a key that
//! the door was given, through what is called, up to what goes out: the reply, the data of an error, what a rule does outside
//! (`out.line`). A program without such a state costs a look at its states.
//!
//! What it does not say, for one warning too few is better than a false one:
//!
//! * a count, a sum or a condition over the rows, any arithmetic, and the keys alone;
//! * rows of which a condition asks the caller and the row at once, however it compares them, or who the owner is, whoever
//!   gives the name: `it.owner == by`;
//! * rows where it is settled who calls: by one of the roles with `read`, or by anything else that is asked of the caller but
//!   that they are there or own a row of it. Whether the state names that role is not asked;
//! * one row that is written in the same call, for whoever may not write it finds none; one of which the `@access` asks
//!   anything; one by a key that is made of the caller, that is stored somewhere, or that is a `Token`; and one that a rule
//!   without a `by` gives to another module, for it cannot ask, and whoever calls it is asked instead;
//! * what a timer or a listener does, what goes into another state or an event, and what a task sends.

use crate::access::CALLER;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::visit::inside;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, Typed};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn rows(p: &Program, typed: &Typed) -> Vec<Diag> {
    let states: Vec<Guarded> = (0..).map(StateId).zip(&p.states).filter_map(|(id, s)| Guarded::of(p, id, s)).collect();
    if states.is_empty() {
        return Vec::new();
    }
    let reach = reach(p, &states);
    let mut found: Vec<(At, DeclRef)> = Vec::new();
    for d in p.own().filter(|d| reach.contains(d) && is_door(p, *d)) {
        let mut walk = Walk {
            p,
            typed,
            states: &states,
            reach: &reach,
            known: BTreeMap::new(),
            here: Here::default(),
            in_access: false,
        };
        walk.enter(d);
        for at in walk.here.sent {
            let own = |d: DeclRef| at.is_in(p.info(d).span);
            match found.iter_mut().find(|(had, _)| *had == at) {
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
        let what = if at.one {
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
        if at.one {
            let row = p.snippet(at.span());
            let row = if row.ends_with(']') { row.to_string() } else { format!("{state}[..]") };
            let whose = owner.map_or_else(|| "..".to_string(), |f| format!("{row}.{f} == {CALLER}"));
            let who = if params(p, door).iter().any(|x| x.name == CALLER) {
                ""
            } else {
                "take who calls, a first parameter `by`, and "
            };
            ways.push(format!("{who}ask it first, `@access({whose})`: for anybody else there is none, `NotFound`"));
        }
        ways.push("ask a `fn` that has an `@access`".to_string());
        if !at.one {
            ways.extend(owner.map(|f| format!("leave the others out, `.filter(it.{f} == {CALLER})`")));
        }
        ways.push(match role {
            Some(role) => format!("let in only who may read them all, `@access({role}({CALLER}))`"),
            None => format!("name in the `@access` of `{state}` who may read them all, and let in only them"),
        });
        let edit = if at.one { self.edit(p, at, door) } else { None };
        let d = Diag::warning("W-LINT-EVERY-ROW", at.span(), what)
            .with_decl(p.qualified(info))
            .with_note(format!(
                "`@access({clause}{more})` hides rows only in a `fn` with an `@access`: {who} reads them all"
            ))
            .with_note(ways.join("; or "));
        edit.into_iter().fold(d, |d, edit| d.with_alternative("only whoever it is of", vec![edit]))
    }

    /// Asks the owner in the `@access` of the door: where the door itself reads the row by one of its parameters, and `by` is
    /// what the row has there.
    fn edit(&self, p: &Program, at: At, door: DeclRef) -> Option<Edit> {
        let (t, i) = self.owner?;
        let TypeDef::Record(fields) = &p.ty(t).def else { return None };
        let owner = fields.get(i as usize)?;
        let params = params(p, door);
        let access: &[Guard] = if let DeclRef::Rule(r) = door { &p.rule(r).access } else { &[] };
        let (row, info) = (p.snippet(at.span()), p.info(door));
        let key = row.strip_suffix(']')?.split_once('[')?.1;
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

/// The rows of a state as a whole, or with `true` one of them, by a key that somebody gave.
type Rows = (StateId, bool);

/// Where they are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct At {
    state: StateId,
    one: bool,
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
        settled.contains(&(self.state, false)) || settled.contains(&(self.state, self.one))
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
        self.given |= more.given;
    }

    /// Of a number or a condition: whom it is about.
    fn told(self) -> Flow {
        Flow { caller: self.caller, given: self.given, ..Flow::default() }
    }

    fn keys_of(self) -> Flow {
        Flow { keys: self.keys.into_iter().chain(self.rows).collect(), rows: BTreeSet::new(), ..self }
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

/// One call under way.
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
    /// What went out.
    sent: BTreeSet<At>,
}

/// A call: of what, with what, and what was settled before it.
type Call = (DeclRef, Vec<Flow>, BTreeSet<Rows>, bool);

/// What a call replies and sends, and what is settled once it has come through.
type Came = (Flow, BTreeSet<At>, BTreeSet<Rows>);

struct Walk<'p> {
    p: &'p Program,
    typed: &'p Typed,
    states: &'p [Guarded],
    reach: &'p BTreeSet<DeclRef>,
    /// One under way is here with nothing, so that a recursion ends.
    known: BTreeMap<Call, Came>,
    here: Here,
    /// While an `@access` is read, which asks who may have the row, whatever it asks of it. A guard asks whether it is time.
    in_access: bool,
}

impl<'p> Walk<'p> {
    /// The call from outside.
    fn enter(&mut self, d: DeclRef) {
        let params = params(self.p, d);
        let is_asked = self.p.door(d).is_some() || params.iter().any(|x| x.name == CALLER);
        let of = |x: &Param| {
            let caller = x.name == CALLER;
            Flow { caller, given: is_asked && !caller, ..Flow::default() }
        };
        let reply = self.run(d, params.iter().map(of).collect());
        self.here.sent.extend(reply.rows);
    }

    fn run(&mut self, d: DeclRef, args: Vec<Flow>) -> Flow {
        let holds_rows = args.iter().any(|x| !x.rows.is_empty() || !x.keys.is_empty());
        let of = args.iter().cloned().fold(Flow::default(), Flow::and).told();
        // It reads as its caller, or nothing of these at all.
        if matches!(d, DeclRef::Fn(f) if !self.p.func(f).access.is_empty()) || !holds_rows && !self.reach.contains(&d) {
            return of;
        }
        let is_called = self.here.is_called || params(self.p, d).iter().any(|x| x.name == CALLER);
        let call = (d, args, self.here.asked.clone(), is_called);
        if let Some((reply, sent, settled)) = self.known.get(&call) {
            self.here.sent.extend(sent);
            self.here.asked.extend(settled);
            return reply.clone();
        }
        self.known.insert(call.clone(), Default::default());
        let names = params(self.p, d).iter().map(|x| x.name).zip(call.1.iter().cloned()).collect();
        let inner = Here { names, asked: call.2.clone(), is_called, ..Here::default() };
        let outer = std::mem::replace(&mut self.here, inner);
        let (access, pre, body): (&[Guard], Vec<&Expr>, &Body) = match d {
            DeclRef::Rule(r) => {
                let r = self.p.rule(r);
                (&r.access, r.pre.iter().map(|c| &c.cond).chain(r.guards.iter().map(|g| &g.cond)).collect(), &r.body)
            }
            DeclRef::Fn(f) => (&[], self.p.func(f).pre.iter().map(|c| &c.cond).collect(), &self.p.func(f).body),
            _ => (&[], Vec::new(), &Body::Declared),
        };
        for (cond, in_access) in access.iter().map(|g| (&g.cond, true)).chain(pre.into_iter().map(|c| (c, false))) {
            self.expr(cond);
            let outer = std::mem::replace(&mut self.in_access, in_access);
            let settled = self.role(cond, true, 0);
            self.in_access = outer;
            self.here.asked.extend(settled);
        }
        if let Body::Define(e) = body {
            // A rule comes through whole or not at all: what it writes in the end is settled from its beginning.
            if let ExprKind::Block(b) = &e.kind {
                b.stmts.iter().for_each(|s| self.asked_to_write(s));
            }
            let value = self.expr(e);
            self.here.reply.add(&value);
        }
        let Here { reply, sent, asked, .. } = std::mem::replace(&mut self.here, outer);
        self.here.sent.extend(&sent);
        self.here.asked.extend(&asked);
        self.known.insert(call, (reply.clone(), sent, asked));
        reply
    }

    /// A row that the caller may not write is `Missing`, and one that the call has made is theirs.
    fn asked_to_write(&mut self, s: &Stmt) {
        let (place, args): (&Place, &[Expr]) = match &s.kind {
            StmtKind::Assign { place, .. } | StmtKind::MemberCall { place, .. } => (place, &[]),
            StmtKind::Mutate { place, args, .. } => (place, args),
            _ => return,
        };
        let is_made = matches!((&s.kind, &place.path[..]), (StmtKind::Assign { .. }, [PlaceStep::Index(_)]));
        // `orders[no].paid = true`, `orders.remove(no)`.
        let is_row =
            matches!(place.path.first(), Some(PlaceStep::Index(_))) || place.path.is_empty() && !args.is_empty();
        if let Some(state) = place.state().filter(|_| is_made || is_row && self.here.is_called) {
            self.here.asked.insert((state, true));
        }
    }

    /// What the caller may read where `e` is `holds`: all rows, for it is settled who they are, or the one that `e` asks about.
    fn role(&mut self, e: &'p Expr, holds: bool, depth: usize) -> BTreeSet<Rows> {
        let all = |w: &Self| w.states.iter().flat_map(|s| [(s.id, false), (s.id, true)]).collect::<BTreeSet<_>>();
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
                let mut out: BTreeSet<Rows> = of_l.intersection(&of_r).copied().collect();
                for (xs, other) in [(of_l, r), (of_r, l)] {
                    if xs.iter().any(|x| x.1 && !out.contains(x)) {
                        let looked_at = self.look_at(other).1.of();
                        out.extend(xs.into_iter().filter(|x| x.1 && looked_at.contains(x)));
                    }
                }
                return out;
            }
            _ => {}
        }
        let (flow, seen) = self.look_at(e);
        let row: BTreeSet<Rows> = seen.of().into_iter().filter(|x| x.1 && (seen.caller || self.in_access)).collect();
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
                    let named = self.states.iter().filter(|s| holds && s.roles.contains(f)).map(|s| (s.id, false));
                    // Who calls and the row: whatever it says of the two, it is asked.
                    let named: BTreeSet<Rows> = named.chain(row.into_iter().filter(|_| holds)).collect();
                    // What it is made of, by the names that it has there.
                    let given: Vec<Flow> =
                        args.iter().map(|a| a.as_ref().map_or_else(Flow::default, |a| self.look_at(a).0)).collect();
                    let names = self.p.func(*f).params.iter().map(|x| x.name).zip(given).collect();
                    let outer = std::mem::replace(&mut self.here.names, names);
                    let made_of = self.role(body, holds, depth + 1);
                    self.here.names = outer;
                    return named.into_iter().chain(made_of).collect();
                }
                _ => holds,
            },
            _ => holds,
        };
        if is_settled {
            let mut out = all(self);
            // Whoever may have one row has no more to do with the others: `orders[no].owner == by`.
            seen.of().iter().filter(|x| x.1).for_each(|(s, _)| {
                out.remove(&(*s, false));
            });
            return out;
        }
        let text = self.p.snippet(e.span);
        let named = self.states.iter().filter(|s| holds && s.asks.contains(text)).map(|s| (s.id, false));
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
        (flow, std::mem::replace(&mut self.here, before).seen)
    }

    /// Looks at a condition: what is settled where it holds, and where it does not.
    fn cond(&mut self, e: &'p Expr) -> [BTreeSet<Rows>; 2] {
        let mut both = self.asks_both(|w| {
            w.expr(e);
        });
        // Of one row it is known on which side it is theirs.
        both.retain(|x| !x.1);
        [true, false].map(|holds| both.iter().copied().chain(self.role(e, holds, 0)).collect())
    }

    /// The rows of which `look` asks something, where it asks something of the caller too.
    fn asks_both(&mut self, look: impl FnOnce(&mut Self)) -> BTreeSet<Rows> {
        let before = std::mem::take(&mut self.here.seen);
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
                let flow = self.here.names.get(name).cloned().unwrap_or_default();
                self.look(flow)
            }
            ExprKind::State(s) => {
                let is_one = self.states.iter().any(|x| x.id == *s);
                let rows = is_one.then(|| At::new((*s, false), e.span)).into_iter().collect();
                self.look(Flow { rows, ..Flow::default() })
            }
            ExprKind::Call { callee, args, .. } => {
                let given: Vec<Flow> =
                    args.iter().map(|x| x.as_ref().map_or_else(Flow::default, |x| self.expr(x))).collect();
                let of = |given: Vec<Flow>| given.into_iter().fold(Flow::default(), Flow::and);
                match callee {
                    Callee::Fn(f) => self.run(DeclRef::Fn(*f), given),
                    Callee::Rule(r) => self.run(DeclRef::Rule(*r), given),
                    Callee::Record(_) | Callee::Variant(..) => of(given),
                    Callee::Effect(op) => {
                        let given = of(given);
                        if self.p.effect_op(*op).is_some_and(|op| op.kind == OpKind::Rule) {
                            self.here.sent.extend(&given.rows);
                        }
                        given.told()
                    }
                    Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => of(given).keys_of(),
                }
            }
            ExprKind::Start { task, args } => {
                let given = args.iter().map(|x| x.as_ref().map_or_else(Flow::default, |x| self.expr(x))).collect();
                self.run(DeclRef::Rule(*task), given);
                Flow::default()
            }
            ExprKind::Fail(f) => {
                let data = self.all(f.args.iter().flatten());
                self.here.sent.extend(&data.rows);
                Flow::default()
            }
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
                let then = self.within(holds, |w| w.expr(then));
                then.and(self.within(fails, |w| w.expr(els)))
            }
            ExprKind::Match { scrutinee, arms } => {
                let mut of = Flow::default();
                let mut both = self.asks_both(|w| {
                    of = w.expr(scrutinee);
                    arms.iter().for_each(|a| w.bind(&a.pattern, &of));
                });
                // `match users[by].role`.
                if of.caller && !self.is_caller(scrutinee) {
                    both.extend(self.states.iter().map(|s| (s.id, false)));
                }
                let each = arms.iter().map(|a| self.within(both.clone(), |w| w.expr(&a.value)));
                each.fold(Flow::default(), Flow::and)
            }
            _ => self.parts(e),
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
        let outer = std::mem::take(&mut self.here.reply);
        self.block(b);
        std::mem::replace(&mut self.here.reply, outer)
    }

    /// `e`, one of what `recv` holds by its key. Whoever has all keys has all rows, and whoever may say any key has any row. A
    /// `Token` is no such key: who has one was given it.
    fn entry(&mut self, e: &'p Expr, recv: &'p Expr, key: &'p Expr) -> Flow {
        let by = self.expr(key);
        let seen = self.here.seen.clone();
        let of = self.expr(recv);
        if !matches!(self.typed.ty(recv), Some(Type::Map(..))) {
            return of;
        }
        self.here.seen = seen;
        let mut rows: BTreeSet<At> =
            by.keys.iter().chain(&by.rows).filter(|at| of.rows.iter().any(|x| x.state == at.state)).copied().collect();
        if let ExprKind::State(s) = recv.kind
            && rows.is_empty()
            && by.given
            && !by.caller
            && !of.rows.is_empty()
            && !matches!(self.typed.ty(key), Some(Type::Token))
        {
            rows.insert(At::new((s, true), e.span));
        }
        self.look(Flow { rows, caller: by.caller || of.caller, ..Flow::default() })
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
                let is_given = name.as_str() == "id" && of.rows.iter().all(|at| at.one);
                return if is_key || is_given { of.keys_of() } else { of };
            }
            Some(Member::Core(head)) => *head,
            _ => return self.parts(e),
        };
        if let (CoreHead::Map, "get", [key]) = (head, name.as_str(), args) {
            return self.entry(e, recv, &key.value);
        }
        let of = self.expr(recv);
        match name.as_str() {
            "keys" | "size" => of.keys_of(),
            "filter" | "find" => {
                let mut kept = of.clone();
                for a in args {
                    let both = self.asks_both(|w| {
                        w.item(&a.value, std::slice::from_ref(&of));
                    });
                    kept = kept.without(&both).without(&self.role_in(&a.value));
                }
                kept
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
            let params = &self.p.lambda(*id).params;
            // One value for several names is a tuple, taken apart.
            let each =
                params.iter().enumerate().map(|(i, x)| (*x, of.get(i).or(of.last()).cloned().unwrap_or_default()));
            self.here.names.extend(each);
        }
        self.expr(f)
    }

    fn bind(&mut self, pattern: &'p Pattern, of: &Flow) {
        match pattern {
            Pattern::Bind(name, _) => {
                self.here.names.insert(*name, of.clone());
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
                let of = self.expr(value);
                self.here.names.insert(*name, of);
            }
            StmtKind::Assign { place, value } => {
                let of = self.expr(value);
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
                return true;
            }
            StmtKind::Assert(e) => {
                self.expr(e);
            }
            StmtKind::For { var, iter, body } => {
                let of = self.expr(iter);
                self.again(|w| {
                    w.here.names.insert(*var, of.clone());
                    w.block(body);
                });
            }
            StmtKind::While { cond, body } => self.again(|w| {
                let [holds, _] = w.cond(cond);
                w.here.asked.extend(holds);
                w.block(body);
            }),
            StmtKind::If { cond, then, els } => {
                let [holds, fails] = self.cond(cond);
                let before = self.here.names.clone();
                let settled = self.here.asked.clone();
                self.here.asked.extend(&holds);
                let then_ends = self.block(then);
                let after = std::mem::replace(&mut self.here.names, before);
                self.here.asked = settled.iter().chain(&fails).copied().collect();
                let else_ends = els.as_ref().is_some_and(|b| self.block(b));
                self.join(after);
                self.here.asked = settled;
                // Behind it stands only who came through: `if not staff(by) { fail NotFound; }`.
                match (then_ends, else_ends) {
                    (true, false) => self.here.asked.extend(fails),
                    (false, true) => self.here.asked.extend(holds),
                    _ => self.here.asked.extend(holds.intersection(&fails)),
                }
                return then_ends && else_ends;
            }
            StmtKind::Match { scrutinee, arms } => {
                let mut of = Flow::default();
                let mut both = self.asks_both(|w| {
                    of = w.expr(scrutinee);
                    arms.iter().for_each(|a| w.bind(&a.pattern, &of));
                });
                // `match users[by].role`.
                if of.caller && !self.is_caller(scrutinee) {
                    both.extend(self.states.iter().map(|s| (s.id, false)));
                }
                self.here.asked.extend(both);
                let (before, mut ends) = (self.here.names.clone(), !arms.is_empty());
                for a in arms {
                    let after = std::mem::replace(&mut self.here.names, before.clone());
                    ends &= self.block(&a.body);
                    self.join(after);
                }
                return ends;
            }
            StmtKind::Expect { subject, .. } => {
                self.expr(subject);
            }
        }
        false
    }

    /// The body of a loop, until a turn of it brings nothing new. What it settles is settled in that turn.
    fn again(&mut self, mut turn: impl FnMut(&mut Self)) {
        loop {
            let (before, settled) = (self.here.names.clone(), self.here.asked.clone());
            turn(self);
            self.join(before.clone());
            self.here.asked = settled;
            if self.here.names == before {
                break;
            }
        }
    }

    fn join(&mut self, other: BTreeMap<Name, Flow>) {
        other.into_iter().for_each(|(name, of)| self.here.names.entry(name).or_default().add(&of));
    }

    /// A `var` holds what is written to it. What goes into a state is there for whoever reads that.
    fn write(&mut self, place: &'p Place, of: Flow, whole: bool) {
        for step in &place.path {
            if let PlaceStep::Index(e) = step {
                self.expr(e);
            }
        }
        if let PlaceRoot::Local { name, .. } = &place.root {
            let had = self.here.names.entry(*name).or_default();
            if whole { *had = of } else { had.add(&of) }
        }
    }
}

fn is_none(p: &Program, e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Variant { .. }) && p.snippet(e.span) == "none"
}

fn is_number(t: &Type) -> bool {
    matches!(t, Type::Int(_) | Type::Word(_) | Type::Decimal(..) | Type::Float(_) | Type::Time)
}
