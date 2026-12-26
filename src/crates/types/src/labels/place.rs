//! What holds a value, and which labels it says. One that goes where its label is not said is `E-LABEL-FLOW`: whoever
//! shows what is in that place would show it.

use super::body::Walk;
use super::flow::Flow;
use super::{Pass, grow};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::{
    Args, DeclInfo, DeclRef, EventId, Expr, Failure, Field, LabelSet, Param, Place, PlaceRoot, PlaceStep, StateId, Ty,
    TypeDef, TypeId,
};
use spec_lang_syntax::Span;

/// A place that a value goes to.
pub(super) struct Holds {
    /// What it is called.
    pub(super) name: String,
    pub(super) says: LabelSet,
    /// Its declaration, where a label for it is written; `None` for one that takes none.
    pub(super) written: Option<Span>,
}

impl Holds {
    /// One that has no label and takes none.
    pub(super) fn open(name: impl Into<String>) -> Holds {
        Holds { name: name.into(), says: LabelSet::NONE, written: None }
    }
}

/// How a declaration is called whose body is in another language.
pub(super) fn foreign(of: &DeclInfo) -> String {
    format!("the foreign `{}`", of.name)
}

impl Pass<'_> {
    /// The parameter `x` of `of`, as a caller sees it. `decl` is whose it is: the author can write a label only on what is
    /// no library's.
    pub(super) fn taken(&self, x: &Param, decl: &DeclInfo, of: &str) -> Holds {
        let own = self.p.module(decl.module).library.is_none();
        Holds {
            name: format!("the parameter `{}` of {of}", x.name),
            says: self.p.labels_of(&x.labels, &x.ty),
            written: own.then_some(x.span),
        }
    }

    /// What `x` has where nobody gives it: its default is a `flow` of the parameters `before` it.
    pub(super) fn left_out(&mut self, x: &Param, flow: Flow, before: &[Flow], under: Flow) -> Flow {
        let Some(default) = &x.default else { return Flow::NONE };
        let how = || format!("`{}` is `{}` where nobody gives it", x.name, self.p.snippet(default.span));
        flow.called(before, under).step(&mut self.steps, default.span, how)
    }

    /// What a pretend keeps as `x`.
    pub(super) fn kept(&self, x: &Param) -> Holds {
        let says = self.p.labels_of(&x.labels, &x.ty);
        Holds { name: format!("the parameter `{}`", x.name), says, written: Some(x.span) }
    }

    /// What stands in a place that has the labels `set`, which is called `name`.
    fn from(&mut self, set: LabelSet, at: Span, name: impl Fn() -> String) -> Flow {
        if set.is_empty() {
            return Flow::NONE;
        }
        Flow::of(set, self.steps.add(None, at, || format!("{} is `{set}`", name())))
    }

    /// A parameter, by what is written on it.
    pub(super) fn param(&mut self, x: &Param) -> Flow {
        self.from(self.p.labels_of(&x.labels, &x.ty), x.span, || format!("the parameter `{}`", x.name))
    }

    pub(super) fn state(&mut self, s: StateId) -> Flow {
        let p = self.p;
        let d = p.state(s);
        self.from(p.labels_of(&d.info.labels, &d.ty), d.info.name_span, || format!("the state `{}`", d.info.name))
    }

    pub(super) fn field(&mut self, f: &Field) -> Flow {
        self.from(self.p.labels_of(&f.labels, &f.ty), f.span, || format!("the field `{}`", f.name))
    }

    /// The field at `i` of a record, or of the variant `tag`.
    pub(super) fn field_of(&mut self, ty: TypeId, tag: Option<u32>, i: u32) -> Flow {
        let fields = match (&self.p.ty(ty).def, tag) {
            (TypeDef::Record(fields), None) => Some(fields),
            (TypeDef::Sum(variants), Some(tag)) => variants.get(tag as usize).map(|v| &v.fields),
            _ => None,
        };
        fields.and_then(|f| f.get(i as usize)).map_or(Flow::NONE, |f| self.field(f))
    }

    /// A value declared to be a `ty`, written at `at`.
    pub(super) fn typed_as(&mut self, ty: &Ty, at: Span) -> Flow {
        self.from(self.p.labels_of(&[], ty), at, || format!("the type of `{}`", self.p.snippet(at)))
    }
}

impl<'p> Walk<'_, 'p> {
    /// `flow` goes at `at` to `place`.
    pub(super) fn goes(&mut self, flow: Flow, at: Span, place: &Holds) {
        let name = &place.name;
        let what = |set| format!("a `{set}` value goes to {name}, which is not `{set}`");
        let Some((mut d, set)) = self.tells(flow.without(place.says), at, what) else { return };
        if let Some(on) = place.written {
            let edit = Edit { span: Span { hi: on.lo, ..on }, text: format!("{set} ") };
            d = d.with_alternative(format!("{name} is `{set}` too, and what it holds is shown to nobody"), vec![edit]);
        }
        self.says(d, set, flow);
    }

    /// What nobody may know hangs on `flow`; `what` says it of the labels that has.
    pub(super) fn tells(
        &mut self,
        flow: Flow,
        at: Span,
        what: impl Fn(LabelSet) -> String,
    ) -> Option<(Diag, LabelSet)> {
        if !self.pass.last {
            return None;
        }
        let settled = self.pass.settled(self.decl, flow);
        let extra = settled.set();
        if extra.is_empty() {
            return None;
        }
        let what = what(extra);
        // The body of a loop is read more than once.
        let is_told = self.pass.errors.iter().any(|d| d.span == Some(at) && d.message == what);
        if is_told || self.pass.leaks.iter().any(|x| x.is(at, &what)) {
            return None;
        }
        let mut d = Diag::error("E-LABEL-FLOW", at, what);
        for (at, how) in self.pass.steps.to(settled.path(extra)) {
            d = d.with_note(format!("{how} ({})", self.pass.p.location(at)));
        }
        Some((d, extra))
    }

    /// The fields of a record or a variant that is made. What a field says is known of whoever reads it there; the rest is
    /// known of the whole value.
    pub(super) fn made(&mut self, fields: &'p [Field], args: &'p Args) -> Flow {
        let mut out = Flow::NONE;
        for (i, f) in fields.iter().enumerate() {
            let given = args.get(i).and_then(Option::as_ref).or(f.default.as_ref());
            let flow = given.map_or(Flow::NONE, |x| self.expr(x));
            out = out.join(flow.without(self.pass.p.labels_of(&f.labels, &f.ty)));
        }
        out
    }

    /// The data of an error: it leaves with the refusal, and by its field alone anybody knows what it is.
    pub(super) fn fails(&mut self, f: &'p Failure) {
        let p = self.pass.p;
        let fields: &[Field] = match f.error.ty.map(|t| &p.ty(t).def) {
            Some(TypeDef::Record(fields)) => fields,
            _ => &[],
        };
        if let Some(t) = f.error.ty {
            self.pass.changed |= !self.pass.raised.contains_key(&t);
            self.pass.raised.entry(t).or_insert(f.error.span);
        }
        for (i, x) in f.args.iter().enumerate() {
            let Some(x) = x else { continue };
            let flow = self.expr(x);
            let mut place = Holds::open(format!("the error `{}`", f.error.name));
            if let Some(field) = fields.get(i) {
                let says = self.pass.field(field);
                self.pass.changed |= grow(&mut self.pass.dead, says);
                // No field of an error may say that it is secret.
                let secret = self.pass.settled(self.decl, flow).set().secret;
                place = Holds {
                    name: format!("the field `{}` of {}", field.name, place.name),
                    says: p.labels_of(&field.labels, &field.ty),
                    written: (!secret).then_some(field.span),
                };
            }
            self.goes(flow, x.span, &place);
        }
    }

    /// What leaves the body for somebody else: an event, a task that waits, a library, a body in another language. It stands
    /// there under the names of these parameters.
    pub(super) fn sent(&mut self, decl: &DeclInfo, params: &'p [Param], args: &'p Args, to: &str) -> Vec<Flow> {
        let mut out: Vec<Flow> = Vec::new();
        for (i, x) in params.iter().enumerate() {
            let given = args.get(i).and_then(Option::as_ref);
            let flow = match (given, &x.default) {
                (Some(a), _) => self.expr(a),
                (None, Some(default)) => self.default(default, &params[..i], &out),
                (None, None) => Flow::NONE,
            };
            let place = self.pass.taken(x, decl, to);
            self.goes(flow, given.map_or(x.span, |a| a.span), &place);
            out.push(flow);
        }
        out
    }

    /// What a parameter gets that is left out: its default names those before it, and nothing that the caller has.
    fn default(&mut self, default: &'p Expr, before: &'p [Param], given: &[Flow]) -> Flow {
        let written: Vec<Flow> = before.iter().map(|x| self.pass.param(x)).collect();
        let env = before.iter().zip(given.iter().zip(written)).map(|(x, (flow, on))| (x.name.as_str(), flow.join(on)));
        let around = std::mem::replace(&mut self.env, env.collect());
        let flow = self.expr(default);
        self.env = around;
        flow
    }

    /// Whoever listens to `event` gets its parameters by name, and is shown with them.
    pub(super) fn heard(&mut self, event: EventId, rule: spec_lang_ir::RuleId) {
        let p = self.pass.p;
        let e = p.event(event);
        for l in e.listeners.iter().filter(|l| l.rule == rule) {
            for (x, from) in p.rule(rule).params.iter().zip(&l.args) {
                let Some(from) = from.and_then(|i| e.params.get(i as usize)) else { continue };
                let flow = self.pass.param(from);
                let info = &p.rule(rule).info;
                let place = self.pass.taken(x, info, &format!("`{}`", info.name));
                self.goes(flow, x.span, &place);
            }
        }
    }

    /// A write of `flow` to `place`.
    pub(super) fn write(&mut self, place: &'p Place, flow: Flow, at: Span) {
        let p = self.pass.p;
        let mut keys = Flow::NONE;
        for step in &place.path {
            if let PlaceStep::Index(k) = step {
                keys = keys.join(self.expr(k));
            }
        }
        let field = |(ty, i): &(TypeId, u32)| match &p.ty(*ty).def {
            TypeDef::Record(fields) => fields.get(*i as usize),
            _ => None,
        };
        let fields: Vec<&Field> = self.pass.typed.fields(place).iter().filter_map(field).collect();
        let inside = fields.iter().fold(LabelSet::NONE, |out, f| out.join(p.labels_of(&f.labels, &f.ty)));
        let flow = flow.join(keys).join(self.under);
        match &place.root {
            PlaceRoot::State(s) => {
                let d = p.state(*s);
                let says = inside.join(p.labels_of(&d.info.labels, &d.ty));
                self.pass.out.add(place.span, says);
                let state = format!("the state `{}`", d.info.name);
                let place = match fields.last() {
                    Some(f) => {
                        Holds { name: format!("the field `{}` in {state}", f.name), says, written: Some(f.span) }
                    }
                    None => Holds { name: state, says, written: Some(d.info.span) },
                };
                self.goes(flow, at, &place);
            }
            PlaceRoot::Local { name, .. } => match self.kept.iter().find(|x| x.name == *name) {
                Some(x) => {
                    let kept = self.pass.kept(x);
                    let says = inside.join(kept.says);
                    self.pass.out.add(place.span, says);
                    self.goes(flow, at, &Holds { says, ..kept });
                }
                None => {
                    let how = || format!("it is put into `{name}`");
                    let flow = flow.without(inside).step(&mut self.pass.steps, place.span, how);
                    let now = self.put(name, flow);
                    self.pass.note(self.decl, place.span, now);
                }
            },
            PlaceRoot::Device(_) => self.goes(flow, at, &Holds::open("a register")),
        }
    }

    /// What the parameters of `d` get here.
    pub(super) fn give(&mut self, d: DeclRef, args: &[Flow]) {
        let (decl, under) = (self.decl, self.under);
        let args: Vec<Flow> = args.iter().map(|a| self.pass.settled(decl, *a)).collect();
        let under = self.pass.settled(decl, under);
        let Some(known) = self.pass.known(d) else { return };
        let mut new = grow(&mut known.under, under);
        for (known, more) in known.params.iter_mut().zip(args) {
            new |= grow(known, more);
        }
        self.pass.changed |= new;
    }
}
