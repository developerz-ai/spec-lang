//! `x.name` and `x.name(args)`: a field, a world's state, an event's argument, or a primitive, as the types say.

use super::{Code, R, atomic};
use crate::node::*;
use crate::prim::Prim;
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::{CoreHead, TypeId, slots_of};
use spec_lang_types::Member;

impl<'p> Code<'_, 'p> {
    pub(super) fn prop(&mut self, e: &'p ir::Expr, recv: &'p ir::Expr, name: &str) -> R<Expr> {
        let (span, ty) = (e.span, self.ty(e)?);
        let value = Box::new(self.receiver(recv)?);
        let kind = match self.low.typed.member(e) {
            Some(Member::Field { ty, index }) => {
                let ty = instance(&value.ty, *ty);
                ExprKind::Field { recv: value, ty, index: *index, name: name.into() }
            }
            Some(Member::VariantField { ty, by_tag }) => {
                let ty = instance(&value.ty, *ty);
                ExprKind::VariantField { recv: value, ty, name: name.into(), by_tag: by_tag.clone() }
            }
            Some(Member::WorldState(state)) => ExprKind::WorldState { recv: value, state: *state },
            Some(Member::EventArg { by_rule }) => {
                ExprKind::EventArg { recv: value, name: name.into(), by_rule: by_rule.clone() }
            }
            Some(Member::GroupItem(i)) => ExprKind::Project { value, path: vec![PathStep::TupleItem(*i)] },
            _ => {
                let value = match self.number_prop(*value, name, ty.clone(), span) {
                    Ok(number) => return Ok(number),
                    Err(value) => value,
                };
                if matches!(value.ty, LTy::Id(_)) && name == "text" {
                    let number = Expr::new(ExprKind::Cast(Box::new(value)), LTy::Int, span);
                    return Ok(Expr::new(ExprKind::Interp(vec![Part::Show(number)]), ty, span));
                }
                let is_array = matches!(value.ty, LTy::Array(..));
                let value = if is_array { items(value) } else { value };
                if is_array && name == "list" {
                    return Ok(value);
                }
                let Some(op) = property(&value.ty, name) else {
                    return Err(self.unsupported(span, format!("`.{name}` of this value")));
                };
                return Ok(Expr::prim(op, vec![value], ty, span));
            }
        };
        Ok(Expr::new(kind, ty, span))
    }

    /// What stands before a dot or an index: a world that stands for the one state of its module is that state.
    pub(super) fn receiver(&mut self, recv: &'p ir::Expr) -> R<Expr> {
        let value = self.expr(recv)?;
        let Some(state) = self.low.typed.only_state(recv) else { return Ok(value) };
        let ty = self.low.erase(&self.low.prog.state(state).ty);
        Ok(atomic::value(Expr::new(ExprKind::WorldState { recv: Box::new(value), state }, ty, recv.span)))
    }

    pub(super) fn method(&mut self, e: &'p ir::Expr, recv: &'p ir::Expr, name: &str, args: &'p [ir::Arg]) -> R<Expr> {
        let (span, ty) = (e.span, self.ty(e)?);
        let Some(Member::Core(head)) = self.low.typed.member(e) else {
            return Err(self.unsupported(span, format!("`.{name}(..)` of this value")));
        };
        let slots = self.slots(*head, name, args)?;
        let value = self.receiver(recv)?;
        // What stands before the dot runs before the arguments, also when those are put aside.
        let at = self.first.len();
        let given = self.by_place(slots.0, &slots.1)?;
        let value = if self.first.len() > at {
            let value = self.aside(value);
            self.first[at..].rotate_right(1);
            value
        } else {
            value
        };
        let refuse = |code: &Self| code.unsupported(span, format!("`.{name}(..)` of this value"));
        if matches!(head, CoreHead::Int | CoreHead::Word | CoreHead::Decimal | CoreHead::Float | CoreHead::Time) {
            let args = given.into_iter().collect::<Option<Vec<Expr>>>().ok_or_else(|| refuse(self))?;
            return self.number_method(value, name, args, ty, span);
        }
        if name == "sum" {
            return Ok(self.sum(items(value), given.into_iter().next().flatten(), ty, span));
        }
        // `filter` and `sort` of a Map are those of its values.
        let is_sequence = matches!(head, CoreHead::List | CoreHead::Array | CoreHead::Set | CoreHead::Range);
        if !is_sequence && !matches!((head, name), (CoreHead::Map, "filter" | "sort")) {
            let op = scalar(*head, name).ok_or_else(|| refuse(self))?;
            let args = std::iter::once(value).chain(given.into_iter().flatten()).collect();
            return Ok(Expr::prim(op, args, ty, span));
        }
        let op = sequence(name, given.first().is_some_and(Option::is_some)).ok_or_else(|| refuse(self))?;
        let mut all = vec![items(value)];
        all.extend(given.into_iter().flatten());
        // `sort` takes its direction last, written or not.
        if matches!(op, Prim::ListSort | Prim::ListSortBy) && all.last().is_none_or(|x| x.ty != LTy::Bool) {
            all.push(Expr::new(ExprKind::Bool(false), LTy::Bool, span));
        }
        // `filter` and `map` of a Set give a Set; what else is one was one before, as an item or the start of a `fold`.
        let gives_set = *head == CoreHead::Set && matches!(op, Prim::ListFilter | Prim::ListMap);
        Ok(match ty.clone() {
            LTy::Set(item) if gives_set => {
                Expr::prim(Prim::SetOfList, vec![Expr::prim(op, all, LTy::List(item), span)], ty, span)
            }
            _ => Expr::prim(op, all, ty, span),
        })
    }

    /// How many parameters a member has, and the arguments as they are written, each with its parameter.
    fn slots(&self, head: CoreHead, name: &str, args: &'p [ir::Arg]) -> R<(usize, Vec<(usize, &'p ir::Expr)>)> {
        let sig = self.low.prog.core.members.get(head, name);
        let names: Vec<&str> = sig.iter().flat_map(|s| s.params.iter().flatten()).map(|x| x.name.as_str()).collect();
        let slots = slots_of(&names, args.iter().map(|a| (a.name.as_deref(), a.span)))
            .map_err(|d: Diag| d.with_decl(self.decl.clone()))?;
        Ok((names.len(), slots.into_iter().zip(args).map(|(slot, a)| (slot, &a.value)).collect()))
    }
}

/// The declared type of a value: what the program calls `declared` is one declaration for each list of arguments here.
fn instance(of: &LTy, declared: TypeId) -> TypeId {
    if let LTy::Named(t) = of { *t } else { declared }
}

/// A List, an array, a Set or a range as the List of its items, a Map as that of its values.
pub(super) fn items(e: Expr) -> Expr {
    let span = e.span;
    match e.ty.clone() {
        LTy::Set(item) => Expr::prim(Prim::SetList, vec![e], LTy::List(item), span),
        LTy::Array(item, _) => Expr::prim(Prim::ArrayList, vec![e], LTy::List(item), span),
        LTy::Map(_, value) => Expr::prim(Prim::MapValues, vec![e], LTy::List(value), span),
        LTy::Range(_) => Expr::prim(Prim::RangeList, vec![e], LTy::list(LTy::Int), span),
        _ => e,
    }
}

fn property(of: &LTy, name: &str) -> Option<Prim> {
    Some(match (of, name) {
        (LTy::Step(_), "event") => Prim::StepEvent,
        (LTy::Step(_), "reply") => Prim::StepReply,
        (LTy::Step(_), "before") => Prim::StepBefore,
        (LTy::Step(_), "after") => Prim::StepAfter,
        (LTy::Step(_), "at") => Prim::StepAt,
        (LTy::World, "at") => Prim::WorldAt,
        (LTy::Trace(_), "steps") => Prim::TraceSteps,
        (LTy::Trace(_), "states") => Prim::TraceStates,
        (LTy::Text, "size") => Prim::TextSize,
        (LTy::Text, "bytes") => Prim::TextBytes,
        (LTy::Bytes, "size") => Prim::BytesSize,
        (LTy::Bytes, "list") => Prim::BytesList,
        (LTy::Date, "year") => Prim::DateYear,
        (LTy::Date, "month") => Prim::DateMonth,
        (LTy::Date, "day") => Prim::DateDay,
        (LTy::Date, "weekday") => Prim::DateWeekday,
        (LTy::Url, "scheme") => Prim::UrlScheme,
        (LTy::Url, "host") => Prim::UrlHost,
        (LTy::Url, "port") => Prim::UrlPort,
        (LTy::Url, "path") => Prim::UrlPath,
        (LTy::Url, "query") => Prim::UrlQuery,
        (LTy::Url, "fragment") => Prim::UrlFragment,
        (LTy::List(_), "size") => Prim::ListSize,
        (LTy::List(_), "first") => Prim::ListFirst,
        (LTy::List(_), "last") => Prim::ListLast,
        (LTy::Set(_), "size") => Prim::SetSize,
        (LTy::Set(_), "list") => Prim::SetList,
        (LTy::Map(..), "size") => Prim::MapSize,
        (LTy::Map(..), "keys") => Prim::MapKeys,
        (LTy::Map(..), "values") => Prim::MapValues,
        (LTy::Map(..), "entries") => Prim::MapEntries,
        (LTy::Range(_), "size") => Prim::RangeSize,
        (LTy::Range(_), "list") => Prim::RangeList,
        _ => return None,
    })
}

fn scalar(head: CoreHead, name: &str) -> Option<Prim> {
    Some(match (head, name) {
        (CoreHead::Text, "trim") => Prim::TextTrim,
        (CoreHead::Text, "lower") => Prim::TextLower,
        (CoreHead::Text, "starts_with") => Prim::TextStartsWith,
        (CoreHead::Text, "contains") => Prim::TextContains,
        (CoreHead::Text, "matches") => Prim::TextMatches,
        (CoreHead::Text, "split") => Prim::TextSplit,
        (CoreHead::Text, "replace") => Prim::TextReplace,
        (CoreHead::Text, "take") => Prim::TextTake,
        (CoreHead::Text, "drop") => Prim::TextDrop,
        (CoreHead::Bytes, "take") => Prim::BytesTake,
        (CoreHead::Bytes, "drop") => Prim::BytesDrop,
        (CoreHead::Bytes, "text") => Prim::BytesText,
        (CoreHead::Map, "get") => Prim::MapGet,
        _ => return None,
    })
}

/// `with_first`: the first parameter has an argument.
fn sequence(name: &str, with_first: bool) -> Option<Prim> {
    Some(match (name, with_first) {
        ("filter", _) => Prim::ListFilter,
        ("map", _) => Prim::ListMap,
        ("flat_map", _) => Prim::ListFlatMap,
        ("fold", _) => Prim::ListFold,
        ("all", _) => Prim::ListAll,
        ("any", _) => Prim::ListAny,
        ("find", _) => Prim::ListFind,
        ("position", _) => Prim::ListPosition,
        ("min", false) => Prim::ListMin,
        ("min", true) => Prim::ListMinBy,
        ("max", false) => Prim::ListMax,
        ("max", true) => Prim::ListMaxBy,
        ("contains", _) => Prim::ListContains,
        ("distinct", _) => Prim::ListDistinct,
        ("reversed", _) => Prim::ListReversed,
        ("sort", false) => Prim::ListSort,
        ("sort", true) => Prim::ListSortBy,
        ("take", _) => Prim::ListTake,
        ("drop", _) => Prim::ListDrop,
        ("zip", _) => Prim::ListZip,
        ("group_by", _) => Prim::ListGroupBy,
        ("get", _) => Prim::ListGet,
        ("join", _) => Prim::ListJoin,
        _ => return None,
    })
}
