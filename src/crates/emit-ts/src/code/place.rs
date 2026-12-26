//! Writes. Values are immutable, so a write to a part gives the root a new value in which each level on the way is
//! copied: a record by `{ ...record, field }`, a map and a list by their `update`, which looks the key up once.
//!
//! The language's order is: the value, the keys, the checks of both, the way to the place, the claims of the values
//! around it. One expression says that when what JavaScript evaluates earlier cannot be told apart; else the value,
//! and the keys when they need it, are held in locals first.

use super::value::its_own;
use super::{Code, prec};
use crate::names::camel;
use crate::plan::changed_claims;
use spec_lang_emit::Text;
use spec_lang_emit::names::value_word;
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::{Expr, ExprKind, Place, PlaceRoot, PlaceStep};
use spec_lang_lir::{DTy, Prim, walk};
use spec_lang_syntax::Span;

/// What is put at a place.
enum New {
    /// A value, whatever is there.
    Value(String),
    /// What the operation makes of the value there.
    Changed(Prim, Vec<Text>),
}

impl Code<'_, '_, '_> {
    /// `place = value`.
    pub fn assign(&mut self, p: &Place, value: &Expr, span: Span) {
        let facts = &self.out.plan.facts;
        let check = p.asks().filter(|c| !facts.check_is_trivial(c));
        let key_check = p.key.as_ref().filter(|c| !facts.check_is_trivial(c));
        let mut way = self.way(p, inner_keys(p) > 0);
        key_check.iter().for_each(|c| way.add(&facts.check(c)));
        let mut made = facts.expr(value);
        check.iter().for_each(|c| made.add(&facts.check(c)));

        let text = self.expr(value).s;
        if p.path.is_empty() || made.commutes(&way) {
            let text = check.into_iter().fold(text, |text, c| self.checked(c, Some(&value.kind), text));
            let keys = self.keys(p, key_check);
            return self.store(p, &keys, New::Value(text), span);
        }
        let is_name = matches!(value.kind, ExprKind::Local(_));
        let value = if is_name { text } else { self.hold("value", &text, Some(&p.ty)) };
        let keys = match check {
            None => self.keys(p, key_check),
            Some(c) => {
                // The value's check comes after every key and before the key's own.
                let keys = self.held_keys(p);
                let checked = self.checked(c, None, value.clone());
                self.line(format!("{checked};"));
                self.with_checked_last(keys, key_check)
            }
        };
        self.store(p, &keys, New::Value(value), span);
    }

    /// `place.push(x)` and the like.
    pub(super) fn mutate(&mut self, p: &Place, op: Prim, args: &[Expr], span: Span) {
        let facts = &self.out.plan.facts;
        let may_miss = walk::keys(p).next().is_some() || matches!(op, Prim::ListInsert | Prim::ListRemove);
        let way = self.way(p, may_miss);
        let given: Vec<Effects> = args.iter().map(|a| facts.expr(a)).collect();
        let hold = !given.iter().all(|a| a.commutes(&way));
        let mut texts = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let text = if op == Prim::AtomicAdd { self.argument(op, i + 1, a) } else { self.expr(a) };
            texts.push(if hold { Text::atom(self.hold("item", &text.s, Some(&a.ty))) } else { text });
        }
        let keys = self.keys(p, None);
        self.store(p, &keys, New::Changed(op, texts), span);
    }

    // ---- keys ----

    /// What the way to the place does: evaluates the keys, reads the root, and fails where nothing is, when it can.
    fn way(&self, p: &Place, may_miss: bool) -> Effects {
        let mut way = reach(p, may_miss);
        walk::keys(p).for_each(|k| way.add(&self.out.plan.facts.expr(k)));
        way
    }

    /// The key or index of each step that has one, printed to be evaluated on the way.
    fn keys(&mut self, p: &Place, check_last: Option<&DTy>) -> Vec<String> {
        let facts = &self.out.plan.facts;
        let reached = reach(p, inner_keys(p) > 0);
        let keys = if walk::keys(p).all(|k| facts.expr(k).commutes(&reached)) {
            walk::keys(p).map(|k| self.expr(k).s).collect()
        } else {
            self.held_keys(p)
        };
        self.with_checked_last(keys, check_last)
    }

    /// The keys, each evaluated in a statement of its own unless it is a name.
    fn held_keys(&mut self, p: &Place) -> Vec<String> {
        let mut keys = Vec::new();
        for k in walk::keys(p) {
            let text = self.expr(k).s;
            let is_name = matches!(k.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Text(_));
            keys.push(if is_name { text } else { self.hold("key", &text, None) });
        }
        keys
    }

    fn with_checked_last(&mut self, mut keys: Vec<String>, check: Option<&DTy>) -> Vec<String> {
        if let Some(check) = check
            && let Some(last) = keys.last_mut()
        {
            *last = self.checked(check, None, std::mem::take(last));
        }
        keys
    }

    // ---- the new root ----

    /// `root = ...;`, the root's value with `new` at the place.
    fn store(&mut self, p: &Place, keys: &[String], new: New, span: Span) {
        let is_value = matches!(new, New::Value(_));
        let root = match &p.root {
            PlaceRoot::State(s) => format!("{}.{}", self.world(span), self.out.plan.state(*s)),
            PlaceRoot::Local(n) => self.local(n, span).0,
        };
        let owns = self.owns(&p.root);
        self.locals.push();
        let value = match new {
            New::Changed(op, args) if owns && p.path.is_empty() => self.changed_there(p, &root, op, args),
            new => self.level(p, &root, 0, &mut keys.iter(), new),
        };
        self.locals.pop();
        match (owns, p.path.is_empty(), is_value) {
            (true, true, true) => self.line(format!("{root} = {};", its_own(value.clone()))),
            (true, ..) => self.line(format!("{value};")),
            (false, ..) => self.line(format!("{root} = {value};")),
        }
        self.forget(&root);
        // `boolean` is a union, so TypeScript narrows it to the literal put there.
        if matches!(value.as_str(), "true" | "false") {
            self.learn(root, value, true);
        }
    }

    /// The new value of what is `depth` steps into the place, whose value `now` reads; every claim that depth has is
    /// asked of it.
    fn level(
        &mut self,
        p: &Place,
        now: &str,
        depth: usize,
        keys: &mut std::slice::Iter<'_, String>,
        new: New,
    ) -> String {
        let value = match p.path.get(depth) {
            None => match new {
                New::Value(v) => v,
                New::Changed(op, args) => self.changed(p, now, op, args),
            },
            Some(PlaceStep::Field { ty, index }) => {
                let field = self.out.plan.field(*ty, 0, *index as usize).to_string();
                let inner = self.level(p, &format!("{now}.{field}"), depth + 1, keys, new);
                format!("{{ ...{now}, {} }}", super::call::property(&field, &inner))
            }
            Some(step @ (PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_))) => {
                let key = keys.next().cloned().unwrap_or_default();
                let is_map = matches!(step, PlaceStep::MapKey(_));
                let [set, update] = match step {
                    PlaceStep::ArrayIndex(_) => ["setItem", "changeItem"],
                    _ if depth == 0 && self.owns(&p.root) => ["putAt", "changeAt"],
                    _ => ["setAt", "updateAt"],
                };
                match new {
                    New::Value(v) if depth + 1 == p.path.len() => {
                        let v = self.kept(p, depth + 1, v);
                        if is_map {
                            format!("{now}.set({key}, {v})")
                        } else {
                            self.runtime(set, &[now.into(), key, v]).s
                        }
                    }
                    new => {
                        let old = self.locals.fresh(&self.word(p, depth + 1));
                        let inner = self.level(p, &old, depth + 1, keys, new);
                        let change = format!("({old}) => {}", super::guarded(&inner));
                        if is_map {
                            format!("{now}.update({key}, {change})")
                        } else {
                            self.runtime(update, &[now.into(), key, change]).s
                        }
                    }
                }
            }
        };
        self.kept(p, depth, value)
    }

    /// The value with every claim the place has at `depth` asked of it, innermost first.
    fn kept(&mut self, p: &Place, depth: usize, value: String) -> String {
        let claims = p.around.iter().filter(|(d, _)| *d as usize == depth);
        claims.fold(value, |value, (_, c)| {
            let claim = self.out.claim(*c);
            self.runtime("keep", &[claim, value]).s
        })
    }

    /// Whether the place is in a list that nobody but the local has.
    fn owns(&self, root: &PlaceRoot) -> bool {
        matches!(root, PlaceRoot::Local(n) if self.locals.lookup(n).is_some_and(|l| l.data.owns))
    }

    /// An operation on all of a list that nobody else has, as a call that changes it. The type of the list asks nothing of
    /// the whole ([`Grown`](spec_lang_lir::facts::Grown)).
    fn changed_there(&mut self, p: &Place, list: &str, op: Prim, mut args: Vec<Text>) -> String {
        if op == Prim::ListRemove {
            args.insert(0, Text::atom(list));
            let args: Vec<String> = args.into_iter().map(|a| a.s).collect();
            return self.runtime("takeOut", &args).s;
        }
        let lir = self.out.plan.lir;
        let facts = &self.out.plan.facts;
        let item = p.asks().map(|c| changed_claims(lir, c).1);
        let item = item.and_then(|c| if let DTy::List(x) = c { Some(&**x) } else { None });
        let item = item.filter(|x| !facts.check_is_trivial(x));
        let given = args.pop().map_or_else(String::new, |x| x.s);
        let given = item.into_iter().fold(given, |x, check| self.checked(check, None, x));
        format!("{list}.push({given})")
    }

    /// What an operation makes of the collection `now` reads. The rest of it conformed already, so only the item it
    /// adds is checked, and the claims on the whole.
    fn changed(&mut self, p: &Place, now: &str, op: Prim, mut args: Vec<Text>) -> String {
        let lir = self.out.plan.lir;
        let facts = &self.out.plan.facts;
        let check = p.asks().filter(|c| !facts.check_is_trivial(c));
        let Some(check) = check else { return self.applied(now, op, args) };
        let (claims, base) = changed_claims(lir, check);
        let item = match base {
            DTy::List(x) | DTy::Array(x, _) | DTy::Set(x) => Some(&**x).filter(|x| !facts.check_is_trivial(x)),
            DTy::Map(..) => None,
            // A size is one of the whole.
            _ => {
                let value = self.applied(now, op, args);
                return self.checked(check, None, value);
            }
        };
        match (op, item) {
            (Prim::ListPush | Prim::SetInsert, Some(item)) => {
                if let Some(x) = args.pop() {
                    args.push(Text::new(self.checked(item, None, x.s), prec::CALL));
                }
            }
            // An index outside the list fails before the item is looked at.
            (Prim::ListInsert, Some(_)) => {
                let value = self.applied(now, op, args);
                return self.checked(check, None, value);
            }
            _ => {}
        }
        let value = self.applied(now, op, args);
        claims.into_iter().fold(value, |value, c| {
            let claim = self.out.claim(c);
            self.runtime("keep", &[claim, value]).s
        })
    }

    fn applied(&mut self, now: &str, op: Prim, args: Vec<Text>) -> String {
        let all: Vec<Text> = std::iter::once(Text::atom(now)).chain(args).collect();
        self.prim(op, &all, &[]).s
    }

    /// What the value `depth` steps into the place is called: by its record's name when the next step is a field.
    fn word(&self, p: &Place, depth: usize) -> String {
        let lir = self.out.plan.lir;
        match p.path.get(depth) {
            Some(PlaceStep::Field { ty, .. }) => camel(&lir.ty(*ty).info.name),
            Some(PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_)) => "inner".to_string(),
            None => camel(&value_word(lir, &p.ty)),
        }
    }
}

/// Reading the root, and a failure where a key on the way finds nothing.
fn reach(p: &Place, may_miss: bool) -> Effects {
    let mut reach = Effects::default();
    match &p.root {
        PlaceRoot::State(s) => reach.reads.insert(*s),
        PlaceRoot::Local(n) => reach.locals_read.insert(n.clone()),
    };
    if may_miss {
        reach.fails.insert("Missing".to_string());
    }
    // Outside of an array the check stops.
    reach.stops = p.path.iter().any(|s| matches!(s, PlaceStep::ArrayIndex(_)));
    reach
}

/// How many keys must be there already: all but a last map key, which a write adds.
fn inner_keys(p: &Place) -> usize {
    let adds = matches!(p.path.last(), Some(PlaceStep::MapKey(_)));
    walk::keys(p).count() - usize::from(adds)
}
