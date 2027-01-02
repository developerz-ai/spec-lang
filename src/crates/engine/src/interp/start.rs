//! The initial world.

use super::constants::Constants;
use super::{Interp, Shared};
use crate::conform::Extents;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::fill::Fills;
use crate::machine::Machine;
use crate::machine::still::Rings;
use crate::value::Value;
use crate::watch::Fuel;
use crate::world::World;
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use spec_lang_world::stack;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

impl<'p> Interp<'p> {
    /// An interpreter at the initial world: every state at its initial value. What another one of the `program` has
    /// worked out is not worked out again.
    pub fn new(program: &'p Checked) -> Halted<Self> {
        Interp::at_the_start(program, program.found::<Shared>().cloned().unwrap_or_default(), None)
    }

    /// One where these stand at the holes of the program. It keeps what it works out to itself.
    pub fn with_fills(program: &'p Checked, fills: Arc<Fills>) -> Halted<Self> {
        Interp::at_the_start(program, Shared::default(), Some(fills))
    }

    /// The same without an initial world, for whoever asks something of values alone: every state is `()`. To make the
    /// world may need a hole that nothing fills yet.
    pub fn without_a_world(program: &'p Checked, fills: Arc<Fills>) -> Self {
        let mut it = Interp::before_the_start(program, Shared::default(), Some(fills));
        it.world.states = vec![Value::Unit; it.prog.states.len()];
        it.world.devices = Rc::new(it.prog.devices.iter().map(|d| zeros(it.prog, d)).collect());
        it.handlers = vec![Vec::new(); it.prog.handlers.len()];
        it
    }

    fn at_the_start(program: &'p Checked, shared: Shared, fills: Option<Arc<Fills>>) -> Halted<Self> {
        let mut it = Interp::before_the_start(program, shared.clone(), fills);
        if !shared.starts(&mut it) {
            let started = it.started();
            shared.tell_begins(started.is_ok());
            it = started?;
            shared.tell_start(&it);
        }
        Ok(it)
    }

    fn before_the_start(program: &'p Checked, shared: Shared, fills: Option<Arc<Fills>>) -> Self {
        let prog = &program.prog;
        let queries = (0..).map(FnId).zip(&prog.fns).filter(|(_, f)| !f.access.is_empty()).map(|(f, _)| f);
        Interp {
            prog,
            typed: &program.typed,
            labels: &program.labels,
            world: World::default(),
            handlers: Vec::new(),
            machine: Machine::default(),
            constants: Constants::none_of(prog.consts.len(), shared),
            fuel: Fuel::of(None),
            depth_left: stack::depth_limit(),
            shapes: Rc::new(Shapes::of(prog)),
            itself: Name::new("self"),
            nothing: Rc::default(),
            rooms: Vec::new(),
            operands: Vec::new(),
            recall: None,
            codes: None,
            trees: 0,
            slots: Vec::new(),
            base: 0,
            gave: Value::Unit,
            runs_in_place: vec![OnceCell::new(); prog.lambdas.len()].into(),
            extents: Extents::default(),
            stands: prog.stands().into(),
            caller: prog.states.iter().any(|s| !s.access.is_empty()).then(|| Name::new("by")),
            queries: Rc::new(queries.map(|f| (f, prog.rows_asked(DeclRef::Fn(f)))).collect()),
            record: None,
            stopped: 0,
            missed: None,
            runs_all: false,
            watch: None,
            fills,
            names: None,
            memos: Vec::new(),
            deep: None,
            rings: Rc::new(Rings::of(prog)),
        }
    }

    /// Whether the program has an initial world.
    pub fn starts(program: &'p Checked) -> bool {
        let known = program.found::<Shared>().and_then(Shared::begins);
        known.unwrap_or_else(|| Interp::new(program).is_ok())
    }

    /// Whether it has one is known from before: nobody has to make it to find out.
    pub fn tell_starts(program: &'p Checked, starts: bool) {
        program.found::<Shared>().into_iter().for_each(|shared| shared.tell_begins(starts));
    }

    fn started(self) -> Halted<Self> {
        let (prog, mut it) = (self.prog, self);
        let mut states = Vec::new();
        for s in &prog.states {
            let v = match &s.init {
                Some(e) => it.eval(&mut Env::default(), e).map_err(|h| match h {
                    Halt::Fail(f) => {
                        let message = format!("the initial value failed with {}", f.name);
                        Diag::error("E-TYPE-MISMATCH", e.span, message).in_decl(&prog.qualified(&s.info)).into()
                    }
                    h => h,
                })?,
                None => it.empty_of(&s.ty).ok_or_else(|| {
                    Diag::error(
                        "E-TYPE-MISMATCH",
                        s.info.span,
                        "a state that is not a collection or an Option needs an initial value",
                    )
                    .in_decl(&prog.qualified(&s.info))
                })?,
            };
            states.push(v);
        }
        for (i, s) in prog.states.iter().enumerate() {
            if let Some(reason) = it.conform(&states[i], &s.ty, LabelSet::of(&s.info.labels))? {
                return Err(Diag::error(
                    "E-CLAIM",
                    s.init.as_ref().map_or(s.info.name_span, |e| e.span),
                    format!("the initial value breaks its type: {reason}"),
                )
                .in_decl(&prog.qualified(&s.info))
                .into());
            }
        }
        it.world.states = states;
        it.world.devices = Rc::new(prog.devices.iter().map(|d| zeros(prog, d)).collect());
        it.handlers = vec![Vec::new(); prog.handlers.len()];
        for pretend in prog.handlers.iter().filter_map(|h| h.pretend) {
            it.install(pretend, vec![None; prog.pretend(pretend).config.len()])?;
        }
        Ok(it)
    }

    /// The empty value of a collection or `Option` type: where a state "starts empty".
    pub fn empty_of(&self, ty: &Ty) -> Option<Value> {
        match ty {
            Ty::Map(..) => Some(Value::Map(Rc::new(BTreeMap::new()))),
            Ty::Set(_) => Some(Value::Set(Rc::new(BTreeSet::new()))),
            Ty::List(_) => Some(Value::list(Vec::new())),
            Ty::Option(_) => Some(Value::Variant(self.prog.option_type, NONE_TAG, Rc::new([]))),
            Ty::Where(t, _) | Ty::Len(t, ..) | Ty::Replicated(t, _) | Ty::Atomic(t) => self.empty_of(t),
            Ty::Named(t, args) => match &self.prog.ty(*t).def {
                TypeDef::Alias(a) => self.empty_of(&a.subst(args)),
                TypeDef::Record(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => None,
            },
            Ty::Unit
            | Ty::Bool
            | Ty::Int
            | Ty::Text
            | Ty::Bytes
            | Ty::Time
            | Ty::Regex
            | Ty::Url
            | Ty::Date
            | Ty::Token
            | Ty::Data
            | Ty::Float
            | Ty::Word(_)
            | Ty::Decimal(_)
            | Ty::Qty(..)
            | Ty::Param(_)
            | Ty::Id(_)
            | Ty::Tuple(_)
            | Ty::Range(_)
            | Ty::RangeOf(_)
            | Ty::Func(..)
            | Ty::Trace(_)
            | Ty::Array(..) => None,
        }
    }
}

/// The registers of a device before anybody touched it. What a chip begins with is for a test to say.
fn zeros(p: &Program, d: &DeviceDecl) -> Vec<Value> {
    let TypeDef::Record(fields) = &p.ty(d.ty).def else { return Vec::new() };
    let zero = |f: &Field| if let Ty::Word(w) = f.ty { Value::Word(w, 0) } else { Value::Int(0) };
    fields.iter().map(zero).collect()
}
