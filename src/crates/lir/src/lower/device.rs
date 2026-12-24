//! `@mmio(addr) layout Uart(..)`: a device, as whoever checks a program sees it. Its registers are a state, a record; what
//! was written to them so far is another, which no world shows. An access is a read or a write of the first.

use super::{Code, Lowerer, R, id32};
use crate::node::*;
use crate::prim::Prim;
use crate::program::{Device, State, StateRole};
use crate::ty::{DTy, LTy};
use spec_lang_ir as ir;
use spec_lang_ir::{DeviceId, ModuleId, RegisterAccess, StateId, Ty};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// One write: the name of the register, and the number.
fn write() -> LTy {
    LTy::Tuple(vec![LTy::Text, LTy::Int])
}

impl Lowerer<'_> {
    /// The devices of the program. Their states stand behind the ledgers, two for each.
    pub(super) fn devices(&self) -> Vec<Device> {
        let first = self.prog.states.len() + self.owned.len();
        let one = |(i, d): (usize, &ir::DeviceDecl)| {
            let access = d.registers.iter().map(|r| r.access);
            Device {
                registers: StateId(id32(first + 2 * i)),
                writes: StateId(id32(first + 2 * i + 1)),
                readable: (0..).zip(access).filter(|(_, a)| *a != RegisterAccess::WriteOnly).map(|(i, _)| i).collect(),
            }
        };
        self.prog.devices.iter().enumerate().map(one).collect()
    }

    /// The states of the devices, beside those that are there. Every register is a word, which nothing asks to be more.
    pub(super) fn device_states(&mut self, states: &[State]) -> Vec<State> {
        let prog = self.prog;
        let mut taken: BTreeSet<(ModuleId, String)> =
            states.iter().map(|s| (s.info.module, s.info.name.clone())).collect();
        let mut out = Vec::new();
        for d in &prog.devices {
            let mut state = |low: &mut Self, name: &str, ty: LTy, init, role| {
                let mut info = low.info(&d.info);
                info.name = name.to_string();
                while !taken.insert((info.module, info.name.clone())) {
                    info.name.push('_');
                }
                let check = DTy::Unchecked(Box::new(ty.clone()));
                out.push(State { info, ty, check, init, role, level: None });
            };
            let name = crate::names::snake(&d.info.name);
            let zeros = self.zeros(d);
            state(self, &name, zeros.ty.clone(), Some(zeros), StateRole::Device);
            state(self, &format!("{name}_writes"), LTy::list(write()), None, StateRole::Kernel);
        }
        out
    }

    /// The type of what a state here holds: one of the program's, a ledger, or what a device has.
    pub(super) fn held_by(&mut self, s: StateId) -> LTy {
        let prog = self.prog;
        if let Some(own) = prog.states.get(s.index()) {
            return self.erase(&own.ty);
        }
        let of = |t| Ty::Named(t, Vec::new());
        let i = s.index() - prog.states.len();
        match self.owned.get(i).copied() {
            Some(owned) => LTy::list(self.erase(&of(owned))),
            None if (i - self.owned.len()).is_multiple_of(2) => {
                self.erase(&of(prog.devices[(i - self.owned.len()) / 2].ty))
            }
            None => LTy::list(write()),
        }
    }

    /// The registers of a device that nobody has touched. What a chip begins with is for a test to say.
    fn zeros(&mut self, d: &ir::DeviceDecl) -> Expr {
        let span = d.info.span;
        let ty = self.erase(&Ty::Named(d.ty, Vec::new()));
        let fields = if let ir::TypeDef::Record(fields) = &self.prog.ty(d.ty).def { fields } else { &Vec::new() };
        let args = fields.iter().map(|f| Some(Expr::new(ExprKind::Int(0), self.erase(&f.ty), span))).collect();
        let kind = match ty {
            LTy::Named(ty) => ExprKind::Construct { ty, tag: None, args },
            _ => ExprKind::Unit,
        };
        Expr::new(kind, ty, span)
    }
}

impl<'p> Code<'_, 'p> {
    /// The registers of `d` as a place.
    pub(super) fn registers(&self, d: DeviceId) -> PlaceRoot {
        PlaceRoot::State(self.low.devices()[d.index()].registers)
    }

    /// `Uart.lsr.read()`, `Uart.thr.write(x)`.
    pub(super) fn register(&mut self, d: DeviceId, field: u32, value: Option<&'p ir::Expr>, span: Span) -> R<Expr> {
        let prog = self.low.prog;
        let decl = prog.device(d);
        let of = self.low.erase(&Ty::Named(decl.ty, Vec::new()));
        let (ir::TypeDef::Record(fields), LTy::Named(ty)) = (&prog.ty(decl.ty).def, of) else {
            return Err(self.unsupported(span, "a register of what is no record"));
        };
        let register = &fields[field as usize];
        let place = Place {
            root: self.registers(d),
            path: vec![PlaceStep::Field { ty, index: field }],
            ty: self.low.erase(&register.ty),
            check: None,
            trusted: false,
            key: None,
            around: Vec::new(),
        };
        let Some(value) = value else { return self.read(&place, span) };
        let value = self.expr(value)?;
        if value.ty == LTy::Never {
            return Ok(value);
        }
        let (mark, mut stmts) = (self.mark(), Vec::new());
        let value = self.hold("value", value, &mut stmts);
        self.reset(mark);
        let number = Expr::new(ExprKind::Cast(Box::new(value.clone())), LTy::Int, span);
        let name = Expr::new(ExprKind::Text(register.name.to_string()), LTy::Text, span);
        let written = Expr::new(ExprKind::Tuple(vec![name, number]), write(), span);
        let writes = Place {
            root: PlaceRoot::State(self.low.devices()[d.index()].writes),
            path: Vec::new(),
            ty: LTy::list(write()),
            ..place.clone()
        };
        stmts.push(Stmt::new(StmtKind::Assign { place, value }, span));
        let push = StmtKind::Mutate { place: writes, op: Prim::ListPush, args: vec![written], was: None };
        stmts.push(Stmt::new(push, span));
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: LTy::Unit, span }), LTy::Unit, span))
    }

    /// `Uart.writes`: every write so far.
    pub(super) fn device_writes(&self, d: DeviceId, span: Span) -> Expr {
        Expr::new(ExprKind::State(self.low.devices()[d.index()].writes), LTy::list(write()), span)
    }
}
