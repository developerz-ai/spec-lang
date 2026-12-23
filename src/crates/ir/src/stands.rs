//! Where the records that a flow is about stand in the states, and which of them a write can move.

use crate::expr::{Place, PlaceRoot, PlaceStep};
use crate::ids::{FlowId, StateId, TypeId, next_id};
use crate::program::{FlowDecl, LabelSet, Program, TypeDef};
use crate::shape::open;
use crate::ty::Ty;

/// One step on the way from the value of a state to a record in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hop {
    /// Of a record.
    Field(u32),
    /// Of a variant.
    Data { tag: u32, index: u32 },
    /// The values of a map, each by its key.
    MapValue,
    /// What an `Option` holds.
    Some,
    /// Of a tuple.
    Item(u32),
}

/// The records of one flow that stand in one state in one way. Each is named by the keys of the maps on the way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    pub flow: FlowId,
    pub state: StateId,
    pub hops: Vec<Hop>,
}

/// What a write at a place is to the records of a [`Stand`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It leaves them as they are.
    None,
    /// It gives the field of the flow a value: a move, also when it is the one the field holds.
    Field,
    /// It writes something that holds them, so many hops down: whichever has another variant then has moved.
    Around(usize),
}

impl Program {
    /// Every way a record of a flow stands in a state, in the order of the states. A flow whose record also stands where it
    /// has no name of its own is in [`Self::nameless`].
    pub fn stands(&self) -> Vec<Stand> {
        self.ways_of_flows().0
    }

    /// The flows whose record stands in a list, a set, a key of a map or a type that holds itself, with the state it does:
    /// which record is which there no key says.
    pub fn nameless(&self) -> Vec<(FlowId, StateId)> {
        self.ways_of_flows().1
    }

    /// The labels of the keys that name a record of stand number `n`: those of its state and of the fields on the way.
    pub fn labels_of_stand(&self, n: u32) -> LabelSet {
        let stands = self.stands();
        let Some(stand) = stands.get(n as usize) else { return LabelSet::NONE };
        let state = self.state(stand.state);
        let mut out = self.labels_of(&state.info.labels, &state.ty);
        let mut at = state.ty.clone();
        for hop in &stand.hops {
            at = match (hop, open(self, &at).0.into_owned()) {
                (Hop::Field(_) | Hop::Data { .. }, Ty::Named(t, args)) => {
                    let field = match (&self.ty(t).def, hop) {
                        (TypeDef::Record(fields), Hop::Field(i)) => fields.get(*i as usize),
                        (TypeDef::Sum(variants), Hop::Data { tag, index }) => {
                            variants.get(*tag as usize).and_then(|v| v.fields.get(*index as usize))
                        }
                        _ => None,
                    };
                    let Some(field) = field else { return out };
                    out = out.join(self.labels_of(&field.labels, &field.ty));
                    field.ty.subst(&args).into_owned()
                }
                (Hop::MapValue, Ty::Map(_, v)) => *v,
                (Hop::Some, Ty::Option(of)) => *of,
                (Hop::Item(i), Ty::Tuple(items)) if (*i as usize) < items.len() => items[*i as usize].clone(),
                _ => return out,
            };
        }
        out
    }

    /// What a deadline of the records of stand number `n` is called: `Life`, as the flow where they stand in one way
    /// only, else `Life_orders_item`, with the state and the fields on the way.
    pub fn name_of_stand(&self, n: u32) -> Option<String> {
        let stands = self.stands();
        let stand = stands.get(n as usize)?;
        let mut name = self.flow(stand.flow).info.name.clone();
        if stands.iter().filter(|s| s.flow == stand.flow).count() > 1 {
            let state = self.state(stand.state);
            name = format!("{name}_{}", state.info.name);
            let mut at = state.ty.clone();
            for hop in &stand.hops {
                let ty = open(self, &at).0.into_owned();
                at = match (hop, ty) {
                    (Hop::Field(i), Ty::Named(t, args)) => {
                        let TypeDef::Record(fields) = &self.ty(t).def else { return Some(name) };
                        let field = fields.get(*i as usize)?;
                        name = format!("{name}_{}", field.name);
                        field.ty.subst(&args).into_owned()
                    }
                    (Hop::MapValue, Ty::Map(_, v)) => *v,
                    _ => return Some(name),
                };
            }
        }
        Some(name)
    }

    /// The sum that the field of `flow` holds.
    pub fn flow_sum(&self, flow: &FlowDecl) -> Option<TypeId> {
        self.sum_at(flow.record, flow.field)
    }

    /// The sum that a field of the record `t` holds.
    pub(crate) fn sum_at(&self, t: TypeId, field: u32) -> Option<TypeId> {
        let TypeDef::Record(fields) = &self.ty(t).def else { return None };
        let Ty::Named(sum, _) = *open(self, &fields.get(field as usize)?.ty).0 else { return None };
        matches!(self.ty(sum).def, TypeDef::Sum(_)).then_some(sum)
    }

    /// The name of a variant of [`Self::flow_sum`].
    pub fn flow_variant(&self, flow: &FlowDecl, tag: u32) -> Option<&str> {
        let TypeDef::Sum(variants) = &self.ty(self.flow_sum(flow)?).def else { return None };
        Some(variants.get(tag as usize)?.name.as_str())
    }

    fn ways_of_flows(&self) -> (Vec<Stand>, Vec<(FlowId, StateId)>) {
        let (mut stands, mut nameless) = (Vec::new(), Vec::new());
        for (s, state) in self.states.iter().enumerate() {
            for (f, flow) in self.flows.iter().enumerate() {
                let (state_id, flow_id) = (StateId(next_id(s)), FlowId(next_id(f)));
                let mut ways =
                    Ways { p: self, of: flow.record, way: Vec::new(), inside: Vec::new(), found: Vec::new() };
                if !ways.ty(&state.ty) {
                    nameless.push((flow_id, state_id));
                }
                stands.extend(ways.found.into_iter().map(|hops| Stand { flow: flow_id, state: state_id, hops }));
            }
        }
        (stands, nameless)
    }
}

impl Stand {
    /// What a write at `place` is to these records.
    pub fn reach(&self, p: &Program, place: &Place) -> Reach {
        if !matches!(place.root, PlaceRoot::State(s) if s == self.state) {
            return Reach::None;
        }
        let mut path = place.path.iter();
        let mut at = Some(p.state(self.state).ty.clone());
        for (depth, hop) in self.hops.iter().enumerate() {
            let Some(step) = path.next() else { return Reach::Around(depth) };
            let ty = at.as_ref().map(|t| open(p, t).0.into_owned());
            at = match (hop, step, ty) {
                (Hop::Field(i), PlaceStep::Field(name), Some(Ty::Named(t, args))) => {
                    let TypeDef::Record(fields) = &p.ty(t).def else { return Reach::None };
                    match fields.get(*i as usize) {
                        Some(f) if f.name == *name => Some(f.ty.subst(&args).into_owned()),
                        _ => return Reach::None,
                    }
                }
                (Hop::MapValue, PlaceStep::Index(_), Some(Ty::Map(_, v))) => Some(*v),
                // No place goes into a variant, an Option or a tuple.
                _ => return Reach::None,
            };
        }
        let flow = p.flow(self.flow);
        match (path.next(), &p.ty(flow.record).def) {
            (None, _) => Reach::Around(self.hops.len()),
            (Some(PlaceStep::Field(name)), TypeDef::Record(fields))
                if fields.get(flow.field as usize).is_some_and(|f| f.name == *name) =>
            {
                Reach::Field
            }
            _ => Reach::None,
        }
    }
}

/// A walk through a type for every way to a record.
struct Ways<'p> {
    p: &'p Program,
    of: TypeId,
    way: Vec<Hop>,
    /// The types around: one that holds itself has no end of ways.
    inside: Vec<TypeId>,
    found: Vec<Vec<Hop>>,
}

impl Ways<'_> {
    /// Notes every way to a record in a value of `ty`. `false`: one stands where it has no name.
    fn ty(&mut self, ty: &Ty) -> bool {
        let ty = open(self.p, ty).0.into_owned();
        match &ty {
            Ty::Named(id, args) => {
                if self.inside.contains(id) {
                    return !self.holds(&ty, &mut Vec::new());
                }
                let p = self.p;
                self.inside.push(*id);
                let mut fine = true;
                match &p.ty(*id).def {
                    TypeDef::Record(fields) => {
                        for (i, f) in fields.iter().enumerate() {
                            fine &= self.on(Hop::Field(next_id(i)), &f.ty.subst(args));
                        }
                    }
                    TypeDef::Sum(variants) => {
                        for (tag, v) in variants.iter().enumerate() {
                            for (i, f) in v.fields.iter().enumerate() {
                                fine &= self.on(Hop::Data { tag: next_id(tag), index: next_id(i) }, &f.ty.subst(args));
                            }
                        }
                    }
                    TypeDef::Alias(_) | TypeDef::Rules(_) => {}
                }
                self.inside.pop();
                if *id == self.of {
                    self.found.push(self.way.clone());
                }
                fine
            }
            Ty::Option(t) => self.on(Hop::Some, t),
            Ty::Map(k, v) => {
                let keys = !self.holds(k, &mut Vec::new());
                self.on(Hop::MapValue, v) && keys
            }
            Ty::Tuple(items) => {
                items.iter().enumerate().fold(true, |fine, (i, t)| self.on(Hop::Item(next_id(i)), t) && fine)
            }
            other => !other.inside().into_iter().any(|t| self.holds(t, &mut Vec::new())),
        }
    }

    fn on(&mut self, hop: Hop, ty: &Ty) -> bool {
        self.way.push(hop);
        let fine = self.ty(ty);
        self.way.pop();
        fine
    }

    /// Whether a value of `ty` can hold such a record, wherever.
    fn holds(&self, ty: &Ty, seen: &mut Vec<TypeId>) -> bool {
        match ty {
            Ty::Named(id, _) if *id == self.of => true,
            Ty::Named(id, _) if seen.contains(id) => false,
            Ty::Named(id, args) => {
                seen.push(*id);
                let mut in_fields =
                    |fields: &[crate::program::Field]| fields.iter().any(|f| self.holds(&f.ty.subst(args), seen));
                match &self.p.ty(*id).def {
                    TypeDef::Record(fields) => in_fields(fields),
                    TypeDef::Sum(variants) => variants.iter().any(|v| in_fields(&v.fields)),
                    TypeDef::Alias(a) => self.holds(&a.subst(args), seen),
                    TypeDef::Rules(_) => false,
                }
            }
            _ => ty.inside().into_iter().any(|t| self.holds(t, seen)),
        }
    }
}
