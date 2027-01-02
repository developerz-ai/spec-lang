//! Which entry of a map a record is of. `orders[n].with(status: Paid)` is one changed field where it is stored at
//! `orders[n]`; stored at another place it is another record, with all its fields.

use super::*;
use crate::unread::bound;
use spec_lang_types::erase;

/// What says which one of many something is. Two that are the same are of the same one; of what has none nobody knows.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum Which {
    /// What was given its name there, and was changed so often.
    Name(Span, u32),
    /// As the text has it: `1`.
    Text(String),
    /// Of the loop over this, in one pass.
    Item(Span),
    Field(Box<Which>, Name),
    All(Vec<Which>),
}

/// Of each map of records the fields by which each entry stands: `orders[n].id` is `n` wherever one is put there.
pub(crate) type StandsBy = BTreeMap<StateId, BTreeSet<Name>>;

/// A record that a rule stores as it was given it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Given {
    pub(super) param: usize,
    /// The fields that the rule changes itself.
    pub(super) changed: Vec<Name>,
    /// Where it stores it.
    at: At,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum At {
    Param(usize),
    /// By this field of the record itself.
    Field(Name),
}

/// What a rule stores where one entry of a state stands.
pub(super) enum Stored {
    /// What stands there, with other values in these fields. `is_sure`: it fails where nothing stands there.
    There {
        changed: Vec<Name>,
        is_sure: bool,
    },
    Given(Given),
    /// Another one, or nobody knows.
    Another,
}

/// Where a value of a body is from.
struct From<'p> {
    root: Root<'p>,
    path: Vec<Step<'p>>,
    /// What `with` has changed since.
    changed: Vec<Name>,
    is_sure: bool,
}

enum Root<'p> {
    State(StateId),
    /// The item of the loop over this.
    Item(Name, &'p Expr),
    /// A parameter, or a name of which nobody knows more.
    Name(Name),
}

enum Step<'p> {
    Field(Name),
    Index(&'p Expr),
}

/// A body that stores something.
pub(super) struct Stores<'a, 'p> {
    pub(super) p: &'p Program,
    pub(super) params: &'p [Param],
    pub(super) body: &'p Expr,
    pub(super) by: &'a StandsBy,
}

impl<'p> Stores<'_, 'p> {
    /// What `place = value` stores, where `place` is an entry of a state.
    pub(super) fn stored(&self, place: &'p Place, value: &'p Expr) -> Stored {
        let (Some(state), Some(from)) = (place.state(), self.from(value)) else { return Stored::Another };
        let From { root, path, changed, is_sure } = from;
        let is_there = match &root {
            Root::State(s) => {
                *s == state && self.is_at(place, &path) || *s == state && self.is_own(place, value, &changed)
            }
            Root::Item(item, over) => self.is_of_the_loop(place, (*item, over), &path, value, &changed),
            Root::Name(name) => {
                let param = self.params.iter().position(|x| x.name == *name && x.mode != Mode::Mut);
                let (Some(param), [], [PlaceStep::Index(key)]) = (param, &path[..], &place.path[..]) else {
                    return Stored::Another;
                };
                let at = match &key.kind {
                    ExprKind::Local(key) => self.params.iter().position(|x| x.name == *key).map(At::Param),
                    _ => self.field_of_itself(key, value).map(At::Field),
                };
                return at.map_or(Stored::Another, |at| Stored::Given(Given { param, changed, at }));
            }
        };
        if is_there && !changed.is_empty() { Stored::There { changed, is_sure } } else { Stored::Another }
    }

    fn from(&self, e: &'p Expr) -> Option<From<'p>> {
        let more = |e: &'p Expr, step: Step<'p>| {
            let mut from = self.from(e)?;
            // A field that was changed is not what stands there.
            from.changed.is_empty().then(|| from.path.push(step))?;
            Some(from)
        };
        let root = |root| Some(From { root, path: Vec::new(), changed: Vec::new(), is_sure: true });
        match &e.kind {
            ExprKind::State(s) => root(Root::State(*s)),
            ExprKind::Local(name) => match self.bound(*name, e.span) {
                Bound::To(e) => self.from(e),
                Bound::Item(over) => root(Root::Item(*name, over)),
                Bound::Unknown => root(Root::Name(*name)),
                Bound::Var => None,
            },
            ExprKind::Prop { recv, name } => more(recv, Step::Field(Name::new(name))),
            ExprKind::Index { recv, key } => more(recv, Step::Index(key)),
            ExprKind::Method { recv, name, args } if name == "get" && args.len() == 1 => {
                more(recv, Step::Index(&args[0].value))
            }
            ExprKind::Else { value, .. } => Some(From { is_sure: false, ..self.from(value)? }),
            ExprKind::With { recv, fields } => {
                let mut from = self.from(recv)?;
                from.changed.extend(fields.iter().map(|(name, _)| *name));
                Some(from)
            }
            _ => None,
        }
    }

    /// What `name`, the word at `at`, was given. Nothing shadows, but what stands beside a block may give the same name to
    /// something else: what it means here is what gave it last before this word.
    fn bound(&self, name: Name, at: Span) -> Bound<'p> {
        let (mut met, mut arms) = (Vec::new(), Vec::new());
        walk_stmts_in_expr(self.p, self.body, &mut |s| match &s.kind {
            StmtKind::Let { name: of, mutable, value, .. } if *of == name => {
                met.push((s.span, if *mutable { Bound::Var } else { Bound::To(value) }));
            }
            StmtKind::For { var, iter, .. } if *var == name => met.push((s.span, Bound::Item(iter))),
            StmtKind::Match { scrutinee, arms: all } => arms.extend(all.iter().map(|x| (&x.pattern, scrutinee))),
            _ => {}
        });
        walk_expr(self.p, self.body, &mut |x| match &x.kind {
            ExprKind::Match { scrutinee, arms: all } => arms.extend(all.iter().map(|x| (&x.pattern, &**scrutinee))),
            ExprKind::Is { value, pattern, .. } => arms.push((&**pattern, &**value)),
            ExprKind::Lambda(id) if self.p.lambda(*id).params.contains(&name) => {
                met.push((self.p.lambda(*id).head, Bound::Unknown));
            }
            _ => {}
        });
        for (pattern, of) in arms {
            let mut names = Vec::new();
            bound(pattern, &mut names);
            // `Some(o)` is all that is there.
            let is_all = matches!(pattern, Pattern::Variant { ty, args, .. } if *ty == self.p.option_type
                && matches!(args[..], [PatArg { pattern: Pattern::Bind(..), .. }]));
            let names = names.into_iter().filter(|(x, _)| *x == name.as_str());
            met.extend(names.map(|(_, to)| (to, if is_all { Bound::To(of) } else { Bound::Unknown })));
        }
        let before = met.into_iter().filter(|(to, _)| to.file == at.file && to.lo <= at.lo);
        before.max_by_key(|(to, _)| to.lo).map_or(Bound::Unknown, |(_, is)| is)
    }

    /// Whether `path`, out of the same state, is `place`.
    fn is_at(&self, place: &Place, path: &[Step<'_>]) -> bool {
        let is_same = |(a, b): (&PlaceStep, &Step<'_>)| match (a, b) {
            (PlaceStep::Field(a), Step::Field(b)) => a == b,
            (PlaceStep::Index(a), Step::Index(b)) => self.is_same_key(a, b),
            _ => false,
        };
        place.path.len() == path.len() && place.path.iter().zip(path).all(is_same)
    }

    /// Whether both say the same, wherever they stand in the body.
    fn is_same_key(&self, a: &Expr, b: &Expr) -> bool {
        let is_steady = |e: &Expr| {
            let mut out = true;
            walk_expr(self.p, e, &mut |x| {
                out &= match &x.kind {
                    ExprKind::Local(name) => {
                        let is_mut = self.params.iter().any(|x| x.name == *name && x.mode == Mode::Mut);
                        !is_mut && !matches!(self.bound(*name, x.span), Bound::Var)
                    }
                    ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Variant { .. } | ExprKind::Const(_) => true,
                    ExprKind::Prop { .. } | ExprKind::Tuple(_) | ExprKind::Interp(_) => true,
                    ExprKind::Unary(..) | ExprKind::Binary(..) => true,
                    _ => false,
                }
            });
            out
        };
        self.p.snippet(a.span) == self.p.snippet(b.span) && is_steady(a) && is_steady(b)
    }

    /// `orders[o.id] = o.with(..)`: the field, of the record that is stored.
    fn field_of_itself(&self, key: &Expr, value: &Expr) -> Option<Name> {
        let ExprKind::Prop { recv, name } = &key.kind else { return None };
        let mut of = value;
        while let ExprKind::With { recv, .. } = &of.kind {
            of = recv;
        }
        match (&recv.kind, &of.kind) {
            (ExprKind::Local(a), ExprKind::Local(b)) if a == b => Some(Name::new(name)),
            _ => None,
        }
    }

    /// Whether it is stored by a field of its own by which each entry stands.
    fn is_own(&self, place: &Place, value: &Expr, changed: &[Name]) -> bool {
        let ([PlaceStep::Index(key)], Some(state)) = (&place.path[..], place.state()) else { return false };
        let is_by = |name: &Name| self.by.get(&state).is_some_and(|x| x.contains(name)) && !changed.contains(name);
        self.field_of_itself(key, value).is_some_and(|name| is_by(&name))
    }

    /// Whether `item`, or its `value`, goes back to where the loop over the values or the entries of the state has it from.
    fn is_of_the_loop(
        &self,
        place: &Place,
        (item, over): (Name, &Expr),
        path: &[Step<'_>],
        value: &Expr,
        changed: &[Name],
    ) -> bool {
        let ([PlaceStep::Index(key)], Some(state)) = (&place.path[..], place.state()) else { return false };
        match path {
            [] => self.is_over(over, "values", state) && self.is_own(place, value, changed),
            [Step::Field(name)] => {
                name.as_str() == "value" && self.is_over(over, "entries", state) && is_the_key(key, item)
            }
            _ => false,
        }
    }
}

enum Bound<'p> {
    To(&'p Expr),
    Item(&'p Expr),
    /// It may be another one behind each write.
    Var,
    Unknown,
}

/// The fields by which the entries of each map of records stand, by all that is ever put there.
pub(crate) fn stands_by(p: &Program) -> StandsBy {
    let mut out = StandsBy::new();
    for (state, d) in (0..).map(StateId).zip(&p.states) {
        let Type::Map(_, of) = erase(p, &d.ty, &[]) else { continue };
        let Type::Named(ty, _) = *of else { continue };
        if let (TypeDef::Record(fields), None) = (&p.ty(ty).def, &d.init) {
            out.insert(state, fields.iter().map(|x| x.name).collect());
        }
    }
    if out.is_empty() {
        return out;
    }
    let nobody = StandsBy::new();
    let bodies = || {
        let of_rules = (0..).map(RuleId).zip(&p.rules);
        of_rules.filter_map(|(r, d)| Some((r, Stores { p, params: &d.params, body: d.body.expr()?, by: &nobody })))
    };
    let mut keep = |state: Option<StateId>, is_kept: &dyn Fn(Name) -> bool| {
        if let Some(held) = state.and_then(|s| out.get_mut(&s)) {
            held.retain(|name| is_kept(*name));
        }
    };
    // `rule put(n: Int, to: Order)` says nothing of it by itself, and each call of it does, where each stands in a body.
    let mut asked: Vec<(RuleId, StateId, usize, usize)> = Vec::new();
    let others = called_by_others(p);
    for (r, stores) in bodies() {
        walk_expr(p, stores.body, &mut |x| {
            if let ExprKind::Borrow { mutable: true, place } = &x.kind {
                keep(place.state(), &|_| false);
            }
        });
        walk_stmts_in_expr(p, stores.body, &mut |s| match &s.kind {
            StmtKind::Assign { place, value } => match (&place.path[..], place.state()) {
                ([PlaceStep::Index(key)], Some(state)) => match stores.stored(place, value) {
                    Stored::Given(Given { param, changed, at: At::Param(at) }) if !others.contains(&r) => {
                        keep(Some(state), &|name| !changed.contains(&name));
                        asked.push((r, state, at, param));
                    }
                    _ => keep(Some(state), &|name| stores.is_put_by(state, key, value, name)),
                },
                ([PlaceStep::Index(_), PlaceStep::Field(of), ..], state) => keep(state, &|name| name != *of),
                // Emptied.
                ([], _) if matches!(&value.kind, ExprKind::MapOf(pairs) if pairs.is_empty()) => {}
                (_, state) => keep(state, &|_| false),
            },
            StmtKind::Mutate { place, op: MutOp::Remove, .. } if place.path.is_empty() => {}
            StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => match &place.path[..] {
                [PlaceStep::Index(_), PlaceStep::Field(of), ..] => keep(place.state(), &|name| name != *of),
                _ => keep(place.state(), &|_| false),
            },
            _ => {}
        });
    }
    for (_, stores) in bodies().filter(|_| !asked.is_empty()) {
        walk_expr(p, stores.body, &mut |x| {
            let (ExprKind::Call { callee: Callee::Rule(r), args, .. } | ExprKind::Start { task: r, args }) = &x.kind
            else {
                return;
            };
            for (_, state, key, value) in asked.iter().filter(|x| x.0 == *r) {
                let given = |i: usize| args.get(i).and_then(Option::as_ref);
                let both = given(*key).zip(given(*value));
                keep(Some(*state), &|name| both.is_some_and(|(key, value)| stores.is_put_by(*state, key, value, name)));
            }
        });
    }
    out.retain(|_, held| !held.is_empty());
    out
}

/// The rules that are called with what no body says: by the outside, an event, or a task that has tried in vain. Where no app
/// says what the outside may call, the program is a part of another, which may call what is `pub`.
fn called_by_others(p: &Program) -> BTreeSet<RuleId> {
    let mut out: BTreeSet<RuleId> =
        p.rules.iter().flat_map(|d| &d.retry).filter_map(|x| x.exhausted.as_ref()).map(|x| x.rule).collect();
    let is_open = |r: RuleId, d: &RuleDecl| {
        !d.triggers.is_empty() || p.door(DeclRef::Rule(r)).is_some() || p.apps.is_empty() && d.info.is_pub
    };
    out.extend((0..).map(RuleId).zip(&p.rules).filter(|(r, d)| is_open(*r, d)).map(|(r, _)| r));
    out
}

impl<'p> Stores<'_, 'p> {
    /// Whether `value`, which is stored at `key` of `state`, has that in its field `name`, if each that stands there has.
    fn is_put_by(&self, state: StateId, key: &'p Expr, value: &'p Expr, name: Name) -> bool {
        let is_put_by = |value: &'p Expr| self.is_put_by(state, key, value, name);
        let is_there =
            |recv: &Expr, of: &Expr| matches!(recv.kind, ExprKind::State(s) if s == state) && self.is_same_key(key, of);
        match &value.kind {
            ExprKind::With { recv, fields } => match fields.iter().rev().find(|(of, _)| *of == name) {
                Some((_, x)) => self.is_same_key(key, x),
                None => is_put_by(recv),
            },
            ExprKind::Else { value, fallback } => is_put_by(value) && is_put_by(fallback),
            ExprKind::Call { callee: Callee::Record(ty), args, .. } => {
                let TypeDef::Record(fields) = &self.p.ty(*ty).def else { return false };
                let arg = fields.iter().position(|x| x.name == name).and_then(|i| args.get(i)?.as_ref());
                arg.is_some_and(|x| self.is_same_key(key, x))
            }
            ExprKind::Index { recv, key: of } => is_there(recv, of),
            ExprKind::Method { recv, name, args } if name == "get" && args.len() == 1 => is_there(recv, &args[0].value),
            ExprKind::Prop { recv, name } if name == "value" => {
                let ExprKind::Local(item) = recv.kind else { return false };
                matches!(self.bound(item, recv.span), Bound::Item(over) if self.is_over(over, "entries", state))
                    && is_the_key(key, item)
            }
            ExprKind::Local(of) => match self.bound(*of, value.span) {
                Bound::Var => false,
                _ if self.field_of_itself(key, value) == Some(name) => true,
                Bound::To(value) => is_put_by(value),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether a loop over `over` is one over the `values` or the `entries` of `state`.
    fn is_over(&self, over: &Expr, which: &str, state: StateId) -> bool {
        let recv = match &over.kind {
            ExprKind::Prop { recv, name } if name == which => recv,
            ExprKind::Method { recv, name, args } if name == which && args.is_empty() => recv,
            _ => return false,
        };
        matches!(recv.kind, ExprKind::State(s) if s == state)
    }
}

/// Whether `key` is that of the entry `item`.
fn is_the_key(key: &Expr, item: Name) -> bool {
    let ExprKind::Prop { recv, name } = &key.kind else { return false };
    name == "key" && matches!(recv.kind, ExprKind::Local(of) if of == item)
}

impl Given {
    /// The fields that are other ones where a rule is given `vals` and stores one of them, if that goes back to its place.
    pub(super) fn changes(&self, state: StateId, vals: &[Val], by: &StandsBy) -> Option<Vec<Name>> {
        let val = vals.get(self.param).filter(|x| x.is_of(state))?;
        let changed: Vec<Name> = val.changed.iter().flatten().chain(&self.changed).copied().collect();
        let is_back = match &self.at {
            At::Field(name) => by.get(&state).is_some_and(|x| x.contains(name)) && !changed.contains(name),
            At::Param(i) => {
                let (at, from) = (vals.get(*i)?.is.as_ref(), val.spot.as_ref()?.entry.as_ref());
                at.is_some() && at == from
            }
        };
        (is_back && !changed.is_empty()).then_some(changed)
    }
}

impl Try<'_, '_> {
    /// `item`, of the loop over `over`, as the one that it is in one pass; of an entry its key and its value too.
    pub(super) fn told_from_others(&self, item: Val, over: &Expr) -> Val {
        let mut item = item.item_at(over.span);
        let is_entry = |of: &Type| matches!(of, Type::Named(t, _) if *t == self.p.core.ids.entry);
        if let (Some(Type::List(of)), Parts::Fields(held)) = (self.w.typed.ty(over), &mut item.parts)
            && is_entry(of)
        {
            held.values_mut().for_each(|x| *x = std::mem::take(x).item_at(over.span));
        }
        item
    }
}

impl Val {
    /// The same as the item of a loop over `at`: in one pass it is one.
    pub(super) fn item_at(mut self, at: Span) -> Val {
        self.is = Some(Which::Item(at));
        if let Some(spot) = &mut self.spot {
            spot.entry.clone_from(&self.is);
        }
        self
    }

    /// The same, of which nobody knows any more which one it is.
    pub(super) fn of_any(mut self) -> Val {
        self.is = None;
        if let Some(spot) = &mut self.spot {
            spot.entry = None;
        }
        self
    }

    /// Which one its field `name` is, where the entries of `by` stand by some.
    pub(super) fn which_field(&self, name: Name, by: &StandsBy) -> Option<Which> {
        let is_changed = self.changed.iter().flatten().any(|x| *x == name);
        let is_by = |spot: &&Spot| spot.fields.is_empty() && by.get(&spot.state).is_some_and(|x| x.contains(&name));
        if let Some(spot) = self.spot.as_ref().filter(is_by) {
            return spot.entry.clone().filter(|_| !is_changed);
        }
        Some(Which::Field(Box::new(self.is.clone()?), name))
    }
}
