//! What only a `machine` body may say (card, Machine altitude), and what a test says of a device.

use super::{Env, runtime};
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{AtomicOp, DeviceId, Expr, Name, Place, Take, TypeDef, TypeId};
use spec_lang_syntax::Span;
use std::rc::Rc;

impl Interp<'_> {
    /// `ref p`: what the callee reads. Of `mut p` too; what the callee leaves there, [`Interp::eval_call`] writes back.
    /// Nobody else sees the place meanwhile, so a copy is as good as the place.
    pub(super) fn borrow(&mut self, env: &mut Env, place: &Place) -> Halted<Value> {
        let keys = self.keys(env, place)?;
        let root = self.root(env, place)?;
        self.read(root, &keys, place.span)
    }

    /// A use of a local that owns its value, which the checker allows once. Handed on, the value lives on.
    pub(super) fn take(&mut self, env: &mut Env, name: Name, how: Take, span: Span) -> Halted<Value> {
        let v = env.get(name).cloned().ok_or_else(|| runtime(span, format!("`{name}` has no value")))?;
        if let Take::Consume(ty) = how
            && !self.world.ends(ty, &v)
        {
            return Err(runtime(span, format!("`{name}` ends a value that nobody owns")));
        }
        Ok(v)
    }

    /// A plain value becomes an owned one of its type. Another with the same content may live: that nobody made two is
    /// for a law to say.
    pub(super) fn mint(&mut self, env: &mut Env, ty: TypeId, value: &Expr) -> Halted<Value> {
        let v = self.eval(env, value)?;
        self.world.owns(ty, v.clone());
        Ok(v)
    }

    /// `p.load(o)`, `p.store(x, o)`, `p.replace_if(old, new, o)`, `p.fetch_add(n, o)`. One core runs here, one step
    /// after the other, so every order gives the same; what a chip adds stays `assumed`.
    pub(super) fn atomic(
        &mut self,
        env: &mut Env,
        place: &Place,
        op: AtomicOp,
        args: &[Expr],
        span: Span,
    ) -> Halted<Value> {
        let keys = self.keys(env, place)?;
        let args = args.iter().map(|x| self.eval(env, x)).collect::<Halted<Vec<_>>>()?;
        let root = self.root(env, place)?;
        let was = self.read(root, &keys, place.span)?;
        let new = match (op, args.as_slice()) {
            (AtomicOp::Load, _) => return Ok(was),
            (AtomicOp::ReplaceIf, [old, _]) if *old != was => return Err(Halt::fail("Changed")),
            (AtomicOp::ReplaceIf, [_, new]) | (AtomicOp::Store, [new]) => new.clone(),
            (AtomicOp::FetchAdd, [Value::Word(_, n)]) if let Value::Word(w, x) = was => Value::Word(w, w.wrap(x + n)),
            _ => return Err(runtime(span, "an atomic operation without what it needs")),
        };
        self.assign(env, place, &keys, new)?;
        Ok(if op == AtomicOp::FetchAdd { was } else { Value::Unit })
    }

    /// `Uart.data.read()`, `Uart.data.write(x)`. What is written stands in its register until the device changes it.
    pub(super) fn device(
        &mut self,
        env: &mut Env,
        (device, field): (DeviceId, u32),
        value: Option<&Expr>,
        span: Span,
    ) -> Halted<Value> {
        let value = value.map(|x| self.eval(env, x)).transpose()?;
        let at = |registers: &mut Vec<Vec<Value>>| -> Option<Value> {
            let register = registers.get_mut(device.index())?.get_mut(field as usize)?;
            Some(match &value {
                Some(v) => std::mem::replace(register, v.clone()),
                None => register.clone(),
            })
        };
        let was = at(Rc::make_mut(&mut self.world.devices)).ok_or_else(|| runtime(span, "no such register"))?;
        let Some(v) = value else { return Ok(was) };
        Rc::make_mut(&mut self.world.written).push((device, field, v));
        Ok(Value::Unit)
    }

    /// `Uart.writes`: every write so far, the name of the register and the number.
    pub(super) fn device_writes(&mut self, device: DeviceId) -> Halted<Value> {
        let TypeDef::Record(fields) = &self.prog.ty(self.prog.device(device).ty).def else { return Ok(Value::Unit) };
        let written = self.world.written.iter().filter(|(d, ..)| *d == device);
        let one = |(_, field, v): &(DeviceId, u32, Value)| {
            let name = fields.get(*field as usize).map_or("", |f| f.name.as_str());
            let number = if let Value::Word(_, n) = v { Value::Int(*n) } else { v.clone() };
            Value::Tuple(Rc::new(vec![Value::Text(name.into()), number]))
        };
        Ok(Value::list(written.map(one).collect()))
    }

    /// The registers of a device, as a test sets them: a value of its layout.
    pub(super) fn registers(&self, device: DeviceId, span: Span) -> Halted<Value> {
        let registers = self.world.devices.get(device.index()).cloned();
        let registers = registers.ok_or_else(|| runtime(span, "no such device"))?;
        Ok(Value::Record(self.prog.device(device).ty, Rc::new(registers)))
    }

    /// Set the registers of a device from its side, which is no access.
    pub(super) fn set_registers(&mut self, device: DeviceId, to: Value, span: Span) -> Halted<()> {
        match (to, Rc::make_mut(&mut self.world.devices).get_mut(device.index())) {
            (Value::Record(_, fields), Some(registers)) => {
                *registers = (*fields).clone();
                Ok(())
            }
            _ => Err(runtime(span, "no such device")),
        }
    }

    /// `s.live(Frame)`: the owned values of a type in a world, ascending.
    pub(super) fn live_values(&mut self, env: &mut Env, world: &Expr, ty: TypeId, span: Span) -> Halted<Value> {
        match self.eval(env, world)? {
            Value::World(s) => Ok(Value::list(s.world.live.get(&ty).cloned().unwrap_or_default())),
            other => Err(runtime(span, format!("`live` asks a world, found {}", show(self.prog, &other)))),
        }
    }
}
