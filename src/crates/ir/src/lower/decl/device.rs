//! `@mmio(addr) layout Uart(...)`: the registers of a device. The layout is the record of their values, and the device
//! says where each stands and who may use it how.

use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::note::clauses;
use crate::program::*;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

/// A field of a layout, as its bytes stand.
struct Placed {
    name: String,
    lo: u64,
    hi: u64,
    access: RegisterAccess,
}

impl Lowerer {
    /// Pass 2: the record, and the device it is the registers of, where it has an address.
    pub(super) fn declare_layout(&mut self, info: DeclInfo, decl: &ast::Decl) -> R<DeclRef> {
        if clauses(&decl.notes, "mmio").next().is_none() {
            return Ok(self.declare_plain_layout(info));
        }
        let d = self.declare_type(info.clone());
        if let DeclRef::Type(ty) = d {
            self.prog.devices.push(DeviceDecl { info, ty, addr: 0, registers: Vec::new() });
        }
        Ok(d)
    }

    /// Pass 6: the address, and the fields of the record: one for each register that has a name of its own. One whose
    /// name begins with `_` only takes room.
    pub(super) fn registers(&mut self, d: DeviceId, m: ModuleId, decl: &ast::Decl) -> R<Vec<Field>> {
        let layout = |at: Span, what: String| IrError::error("E-LAYOUT", at, what);
        let mut addr = 0;
        for a in clauses(&decl.notes, "mmio") {
            let n = self.const_int(m, a)?;
            addr = u64::try_from(n).map_err(|_| layout(a.span, format!("{n} is no address: one is a u64")))?;
        }
        let (mut fields, mut at, mut placed) = (Vec::new(), 0u64, Vec::<Placed>::new());
        for p in decl.params.iter().flatten() {
            let mut access = RegisterAccess::ReadWrite;
            for n in &p.notes {
                match n.path.dotted().as_str() {
                    word @ ("ro" | "wo") => {
                        if access != RegisterAccess::ReadWrite {
                            let what = "a register is `@ro`, `@wo` or neither";
                            return Err(IrError::error("E-NOTE-DUP", n.span, what));
                        }
                        access = if word == "ro" { RegisterAccess::ReadOnly } else { RegisterAccess::WriteOnly };
                    }
                    "at" => {
                        for a in clauses(std::slice::from_ref(n), "at") {
                            let n = self.const_int(m, a)?;
                            at = u64::try_from(n).map_err(|_| layout(a.span, format!("{n} is no offset")))?;
                        }
                    }
                    other => {
                        let what = format!("`@{other}` does not belong on a register");
                        return Err(IrError::error("E-NOTE-PLACE", n.span, what)
                            .with_expected("`@ro`, `@wo` or `@at(offset)`", format!("`@{other}`")));
                    }
                }
            }
            let pads = p.name.name.starts_with('_');
            let size = match &p.ty {
                Some(ty) if pads => self.room(m, ty)?,
                Some(ty) => match self.lower_ty(m, ty)? {
                    Ty::Word(w) => u64::from(w.bits() / 8),
                    _ => {
                        let what = "a register is read and written as a whole number of its width";
                        return Err(layout(ty.span, what.into())
                            .with_expected("u8, u16, u32, u64 or one with a sign", self.prog.snippet(ty.span)));
                    }
                },
                None => {
                    let what = format!("the register `{}` needs a type", p.name.name);
                    return Err(IrError::error("E-TYPE-MISMATCH", p.span, what));
                }
            };
            let end = at.checked_add(size).filter(|end| addr.checked_add(*end).is_some());
            let hi = end.ok_or_else(|| layout(p.span, "the register stands behind the last address".into()))?;
            if !pads {
                if (addr + at) % size != 0 {
                    let what =
                        format!("`{}` stands at {at}, and one of {size} bytes at a multiple of {size}", p.name.name);
                    return Err(layout(p.span, what));
                }
                if let Some(q) = placed.iter().find(|q| q.lo < hi && at < q.hi && !is_pair(q, at, hi, access)) {
                    let what = format!("`{}` and `{}` are the same bytes", p.name.name, q.name);
                    let note = "two registers share an address where one is `@ro` and the other `@wo`";
                    return Err(layout(p.span, what).with_note(note));
                }
                placed.push(Placed { name: p.name.name.clone(), lo: at, hi, access });
                let plain = ast::Param { notes: Vec::new(), ..p.clone() };
                fields.push((plain, Register { offset: at, access }));
            }
            at = hi;
        }
        let (params, registers): (Vec<ast::Param>, Vec<Register>) = fields.into_iter().unzip();
        let device = &mut self.prog.devices[d.index()];
        (device.addr, device.registers) = (addr, registers);
        self.lower_fields(m, &params)
    }

    /// How many bytes a field without a name of its own takes: `_: u8`, `_pad: Bytes[3]`.
    fn room(&mut self, m: ModuleId, ty: &ast::Expr) -> R<u64> {
        if let AK::Index(of, args) = &ty.kind
            && let (Some("Bytes"), [n]) = (of.as_name(), args.as_slice())
        {
            let bytes = self.const_int(m, &n.value)?;
            return u64::try_from(bytes).map_err(|_| IrError::error("E-LAYOUT", n.span, format!("{bytes} is no size")));
        }
        match self.lower_ty(m, ty)? {
            Ty::Word(w) => Ok(u64::from(w.bits() / 8)),
            _ => Err(IrError::error("E-LAYOUT", ty.span, "this takes no number of bytes").with_note("`Bytes[3]` does")),
        }
    }
}

/// One address that a device reads as one register and writes as another.
fn is_pair(q: &Placed, lo: u64, hi: u64, access: RegisterAccess) -> bool {
    use RegisterAccess::{ReadOnly, WriteOnly};
    (q.lo, q.hi) == (lo, hi) && matches!((q.access, access), (ReadOnly, WriteOnly) | (WriteOnly, ReadOnly))
}
