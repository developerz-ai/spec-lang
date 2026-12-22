//! The initial world.

use super::constants::Constants;
use super::{Interp, Shared};
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::machine::Machine;
use crate::value::Value;
use crate::watch::Fuel;
use crate::world::World;
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use spec_lang_world::stack;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'p> Interp<'p> {
    /// What others need who [`Interp::beside`] this one, now and as it finds out more.
    pub fn share(&mut self) -> Shared {
        if let Some(shared) = &self.constants.shared {
            return shared.clone();
        }
        let shared = Shared::default();
        self.constants.tell(&shared);
        shared.tell_start(self);
        shared
    }

    /// An interpreter of the same `program` at its initial world, which works out nothing that is known already.
    pub fn beside(program: &'p Checked, shared: &Shared) -> Halted<Self> {
        let mut it = Interp::nowhere(program);
        it.constants.tell(shared);
        if shared.starts(&mut it) { Ok(it) } else { it.started() }
    }

    /// An interpreter at the initial world: every state at its initial value.
    pub fn new(program: &'p Checked) -> Halted<Self> {
        Interp::nowhere(program).started()
    }

    /// One without a world.
    fn nowhere(program: &'p Checked) -> Self {
        let prog = &program.prog;
        Interp {
            prog,
            typed: &program.typed,
            world: World::default(),
            handlers: Vec::new(),
            machine: Machine::default(),
            constants: Constants::none_of(prog.consts.len()),
            fuel: Fuel::of(None),
            depth_left: stack::depth_limit(),
            shapes: Rc::new(Shapes::of(prog)),
            stands: prog.stands().into(),
            record: None,
            stopped: 0,
            watch: None,
            names: None,
        }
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
            if let Some(reason) = it.conform(&states[i], &s.ty)? {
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
            Ty::Option(_) => Some(Value::Variant(self.prog.option_type, NONE_TAG, Rc::new(Vec::new()))),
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
