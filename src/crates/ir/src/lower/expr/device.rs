//! `Uart.data.read()`, `Uart.data.write(x)`, and `Uart.writes` in a test.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::program::TypeDef;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

impl Lowerer {
    /// The device that `e` names.
    fn device_named(&self, cx: &Cx, e: &ast::Expr) -> Option<DeviceId> {
        if self.prog.devices.is_empty() {
            return None;
        }
        match self.binding_of(cx, e)?.ok()? {
            Binding::Decl(DeclRef::Type(t)) => self.prog.device_of(t),
            _ => None,
        }
    }

    /// The register that `e` names, by its place among the fields: `Uart.data`.
    pub(crate) fn register_named(&self, cx: &Cx, e: &ast::Expr) -> Option<(DeviceId, u32)> {
        let AK::Field(of, name) = &e.kind else { return None };
        let d = self.device_named(cx, of)?;
        let TypeDef::Record(fields) = &self.prog.ty(self.prog.device(d).ty).def else { return None };
        Some((d, next_id(fields.iter().position(|f| f.name == name.name)?)))
    }

    /// `Uart.data.read()`, `Uart.data.write(x)`.
    pub(super) fn device_call(
        &mut self,
        cx: &mut Cx,
        (recv, name): (&ast::Expr, &ast::Ident),
        args: &[ast::Arg],
        span: Span,
    ) -> R<Option<Expr>> {
        let Some((device, field)) = self.register_named(cx, recv) else { return Ok(None) };
        let (op, takes) = match name.name.as_str() {
            "read" => (DevOp::Read, 0),
            "write" => (DevOp::Write, 1),
            other => {
                let what = format!("a register has no `{other}`: it has `read()` and `write(x)`");
                return Err(IrError::error("E-TYPE-MISMATCH", name.span, what));
            }
        };
        if cx.body != BodyKind::Rule {
            let what = "a device may answer each read otherwise, so only a rule asks it";
            return Err(IrError::error("E-EFFECT-KIND", span, what));
        }
        let args = self.lower_positional(cx, args)?;
        if args.len() != takes {
            let what = if takes == 0 { "`read` takes nothing" } else { "`write` takes one value" };
            return Err(IrError::error("E-TYPE-ARITY", span, what));
        }
        let value = args.into_iter().next().map(Box::new);
        Ok(Some(Expr::new(ExprKind::Device { device, field, op, value }, span)))
    }

    /// `Uart.writes`: what a test asks of a device. The registers themselves are not read as they are.
    pub(super) fn device_field(&self, cx: &Cx, e: &ast::Expr) -> R<Option<Expr>> {
        let AK::Field(of, name) = &e.kind else { return Ok(None) };
        let Some(device) = self.device_named(cx, of) else { return Ok(None) };
        let text = self.prog.snippet(e.span);
        match (self.register_named(cx, e), name.name.as_str()) {
            (Some(_), _) => {
                let what = format!("`{text}` is a register, and no value");
                let note = format!("a rule reads it, `{text}.read()`; a test sees what was written, `Uart.writes`");
                Err(IrError::error("E-NAME-KIND", e.span, what)
                    .with_note(note.replace("Uart", self.prog.snippet(of.span))))
            }
            (None, "writes") if cx.body == BodyKind::Test => {
                Ok(Some(Expr::new(ExprKind::DeviceWrites(device), e.span)))
            }
            (None, "writes") => {
                let what = "only a test sees what was written to a device";
                Err(IrError::error("E-EFFECT-KIND", e.span, what))
            }
            // `Uart.can_send(u)` is called, and says so itself.
            (None, other) => {
                Err(IrError::error("E-NAME-UNKNOWN", name.span, format!("no register is called `{other}`")))
            }
        }
    }
}
