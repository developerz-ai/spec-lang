//! What only a `machine` body may say (card, Machine altitude), and what a test says of a device.

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{AtomicOp, DevOp, DeviceId, Expr, Order, Place, Take, TypeId};
use spec_lang_syntax::Span;

impl Interp<'_> {
    /// `ref p`: what the callee reads. Of `mut p` too; what the callee leaves there, [`Interp::eval_call`] writes back.
    /// Nobody else sees the place meanwhile, so a copy is as good as the place.
    pub(super) fn borrow(&mut self, env: &mut Env, place: &Place) -> Halted<Value> {
        let keys = self.keys(env, place)?;
        let root = self.root(env, place)?;
        self.read(root, &keys, place.span)
    }

    /// A use of a local that owns its value: after it the local holds nothing.
    pub(super) fn take(&mut self, _env: &mut Env, _name: &str, _how: Take, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a use of an owned value"))
    }

    /// A plain value becomes the one owned value of its type with that content.
    pub(super) fn mint(&mut self, _env: &mut Env, _ty: TypeId, _value: &Expr, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a value that becomes owned"))
    }

    /// `p.load(o)`, `p.store(x, o)`, `p.replace_if(old, new, o)`, `p.fetch_add(n, o)`.
    pub(super) fn atomic(
        &mut self,
        _env: &mut Env,
        _place: &Place,
        _op: AtomicOp,
        _args: &[Expr],
        _order: Order,
        span: Span,
    ) -> Halted<Value> {
        Err(Halt::unsupported(span, "an atomic operation"))
    }

    /// `Uart.data.read()`, `Uart.data.write(x)`.
    pub(super) fn device(
        &mut self,
        _env: &mut Env,
        _device: DeviceId,
        _field: u32,
        _op: DevOp,
        _value: Option<&Expr>,
        span: Span,
    ) -> Halted<Value> {
        Err(Halt::unsupported(span, "a register of a device"))
    }

    /// `Uart.writes`: every write so far.
    pub(super) fn device_writes(&mut self, _device: DeviceId, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "the writes of a device"))
    }

    /// The registers of a device, as a test sees them.
    pub(super) fn registers(&self, _device: DeviceId, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "a register of a device"))
    }

    /// Set the registers of a device from its side.
    pub(super) fn set_registers(&mut self, _device: DeviceId, _to: Value, span: Span) -> Halted<()> {
        Err(Halt::unsupported(span, "a register of a device"))
    }

    /// `s.live(Frame)`: the owned values of a type in a world, ascending.
    pub(super) fn live_values(&mut self, _env: &mut Env, _world: &Expr, _ty: TypeId, span: Span) -> Halted<Value> {
        Err(Halt::unsupported(span, "`live`"))
    }
}
