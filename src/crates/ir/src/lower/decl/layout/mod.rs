//! `layout Page(crc: u32, ..)`, one that is no device: a record, and how each field stands as bytes. The fields stand one
//! behind the other without a gap; [`codec`] writes the two functions between the record and its bytes.

mod codec;

use super::params::new_field;
use crate::error::IrError;
use crate::expr::{BinOp, CmpOp, Expr, ExprKind};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::note::clauses;
use crate::name::Name;
use crate::num::Ratio;
use crate::program::*;
use crate::ty::{Claim, ClaimUse, MOST_ITEMS, RangeTy, Size, Ty};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK};

/// The most bits that may share bytes: a number of them is a machine word.
const MOST_BITS: u64 = 64;

fn wrong(at: Span, what: impl Into<String>) -> IrError {
    IrError::error("E-LAYOUT", at, what)
}

/// A field as it is written: its value, and how it stands as bytes.
struct Written {
    ty: Ty,
    form: Form,
}

impl Lowerer {
    pub(super) fn declare_plain_layout(&mut self, info: DeclInfo) -> DeclRef {
        let d = self.declare_type(info);
        if let DeclRef::Type(ty) = d {
            self.prog.layouts.push(LayoutDecl { ty, little: true, size: None, parts: Vec::new(), claim: None });
        }
        d
    }

    /// Pass 6, once every other type is known: the fields of the record, one for each that has a name of its own. One
    /// whose name begins with `_` only takes room.
    pub(super) fn layout_fields(&mut self, t: TypeId, m: ModuleId, decl: &ast::Decl) -> R<Vec<Field>> {
        let mut size = None;
        for a in clauses(&decl.notes, "size") {
            size = Some(self.bytes(m, a)?);
        }
        let mut little = true;
        for a in clauses(&decl.notes, "endian") {
            little = match a.as_name() {
                Some("little") => true,
                Some("big") => false,
                _ => {
                    let e = IrError::error("E-NOTE-ARG", a.span, "the bytes of a word stand one way or the other");
                    return Err(e.with_expected("`little` or `big`", self.prog.snippet(a.span)));
                }
            };
        }
        let mut fields: Vec<Field> = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        for p in decl.params.iter().flatten() {
            if let Some(last) = parts.last().filter(|x| x.form == Form::Rest) {
                return Err(wrong(p.span, "nothing stands behind a `Rest`: it takes all that is left")
                    .with_note(format!("the rest is at {}", self.prog.location(last.span))));
            }
            let Some(ty) = &p.ty else {
                let what = format!("field `{0}` needs a type: `{0}: u32`", p.name.name);
                return Err(IrError::error("E-TYPE-MISMATCH", p.span, what));
            };
            let mut at = None;
            for a in clauses(&p.notes, "at") {
                at = Some(self.bytes(m, a)?);
            }
            let Written { ty, form } = self.field_form(m, ty, &fields)?;
            let mut part = Part { field: None, form, at, span: p.span };
            if p.name.name.starts_with('_') {
                if part.form.is_open() {
                    return Err(wrong(p.span, "what only takes room takes the same room in every value"));
                }
                if let Some(d) = &p.default {
                    return Err(wrong(d.span, format!("`{}` holds no value: its bytes are 0", p.name.name)));
                }
            } else {
                part.field = Some(next_id(fields.len()));
                let notes = p.notes.iter().filter(|n| n.path.dotted() != "at").cloned().collect();
                let labels = self.labels_on(m, "field", &ast::Param { notes, ..p.clone() })?;
                let default = match &p.default {
                    Some(d) => Some(self.lower_expr(&mut Cx::new(m, BodyKind::Value), d)?),
                    None => None,
                };
                fields.push(Field { name: new_field(&fields, &p.name)?, ty, default, labels, span: p.span });
            }
            parts.push(part);
        }
        let ends = parts.last().is_some_and(|x| x.form == Form::Rest);
        if size.is_some() && !ends && parts.iter().any(|x| x.form.is_open()) {
            let what = "the parts come to `@size` only where one takes what is left: `rest: Rest`";
            return Err(wrong(decl.name.span, what));
        }
        if let Some(l) = self.prog.layouts.iter_mut().find(|l| l.ty == t) {
            (l.little, l.size, l.parts) = (little, size, parts);
        }
        Ok(fields)
    }

    fn bytes(&self, m: ModuleId, e: &ast::Expr) -> R<u64> {
        let n = self.const_int(m, e)?;
        u64::try_from(n).map_err(|_| wrong(e.span, format!("{n} is no number of bytes")))
    }

    /// The type of a field, and how it stands as bytes; `before` are the fields before it.
    fn field_form(&mut self, m: ModuleId, e: &ast::Expr, before: &[Field]) -> R<Written> {
        let is_free = |lw: &Self, name: &ast::Expr| !lw.is_declared(m, name);
        match &e.kind {
            AK::Binary(AB::Where, of, claim) => {
                let Written { ty, form } = self.field_form(m, of, before)?;
                Ok(Written { ty: self.claimed(m, ty, claim)?, form })
            }
            AK::Name(n) if n == "Bit" && is_free(self, e) => {
                Ok(Written { ty: Ty::Bool, form: Form::Bits { width: 1, is_bool: true } })
            }
            AK::Name(n) if n == "Rest" && is_free(self, e) => Ok(Written { ty: Ty::Bytes, form: Form::Rest }),
            AK::Index(of, args) if of.as_name() == Some("Bits") && is_free(self, of) => {
                let [ast::Arg { name: None, value, .. }] = args.as_slice() else {
                    return Err(IrError::error("E-TYPE-ARITY", e.span, "`Bits[..]` takes how many: `Bits[12]`"));
                };
                let n = self.const_int(m, value)?;
                let width = u32::try_from(n).ok().filter(|n| (1..=MOST_BITS).contains(&u64::from(*n)));
                let width = width.ok_or_else(|| wrong(value.span, format!("a number has 1 to {MOST_BITS} bits")))?;
                let hi = Ratio::from((1_i128 << width) - 1);
                let ty = Ty::Range(Box::new(RangeTy { base: Ty::Int, lo: Ratio::ZERO, hi, inclusive: true }));
                Ok(Written { ty, form: Form::Bits { width, is_bool: false } })
            }
            AK::Index(of, args) => match (of.as_name(), args.as_slice()) {
                (Some("Array"), [item, count]) if let Some(i) = self.counted_by(&count.value, before)? => {
                    let ty = self.lower_ty(m, &item.value)?;
                    let form = Form::Counted(Box::new(self.form_of(&ty, item.value.span)?), i);
                    Ok(Written { ty: Ty::List(Box::new(ty)), form })
                }
                (Some("Bytes"), [count]) if let Some(i) = self.counted_by(&count.value, before)? => {
                    Ok(Written { ty: Ty::Bytes, form: Form::Run(i) })
                }
                _ => self.plain_form(m, e),
            },
            _ => self.plain_form(m, e),
        }
    }

    /// The field before this one that `count` names, which says how many there are.
    fn counted_by(&self, count: &ast::Expr, before: &[Field]) -> R<Option<u32>> {
        let Some(i) = count.as_name().and_then(|n| before.iter().position(|f| f.name == n)) else { return Ok(None) };
        match self.form_of(&before[i].ty, count.span) {
            Ok(Form::Word(w)) if !w.signed() => Ok(Some(next_id(i))),
            _ => Err(wrong(count.span, "how many there are is a `u8`, `u16`, `u32` or `u64`")),
        }
    }

    fn plain_form(&mut self, m: ModuleId, e: &ast::Expr) -> R<Written> {
        let ty = self.lower_ty(m, e)?;
        Ok(Written { form: self.form_of(&ty, e.span)?, ty })
    }

    /// How a value of `ty` stands as bytes, whatever claims it meets.
    fn form_of(&self, ty: &Ty, at: Span) -> R<Form> {
        let count = |n: &Size| n.known().and_then(|n| u64::try_from(n).ok());
        let form = match ty {
            Ty::Word(w) => Some(Form::Word(*w)),
            Ty::Bool => Some(Form::Bool),
            Ty::Len(of, lo, hi) if **of == Ty::Bytes && lo == hi => count(lo).map(Form::Bytes),
            Ty::Array(of, n) => {
                let of = Box::new(self.form_of(of, at)?);
                count(n).map(|n| Form::Array(of, n))
            }
            Ty::Where(of, _) => return self.form_of(of, at),
            Ty::Named(t, args) if self.prog.layout_of(*t).is_some() && args.is_empty() => Some(Form::Layout(*t)),
            Ty::Named(t, args) => match &self.prog.ty(*t).def {
                TypeDef::Alias(of) => return self.form_of(&of.subst(args), at),
                _ => None,
            },
            _ => None,
        };
        form.ok_or_else(|| {
            wrong(at, format!("`{}` says no number of bytes", self.prog.snippet(at))).with_note(
                "`u8` to `i64`, `Bool`, `Bit`, `Bits[n]`, `Bytes[n]`, `Array[T, n]`, another layout, and `Rest` do; the `n` of the last two may be a field before it",
            )
        })
    }

    /// The end of pass 6: that each layout is as large as it says, and what is asked of its values.
    pub(in crate::lower) fn place_layouts(&mut self) {
        let layouts: Vec<TypeId> = self.prog.layouts.iter().map(|l| l.ty).collect();
        for t in &layouts {
            if let Err(e) = self.no_layout_inside_itself(*t, &mut Vec::new()) {
                return self.err(e);
            }
        }
        for t in layouts {
            if let Err(e) = self.place_layout(t) {
                let name = self.prog.qualified(&self.prog.ty(t).info);
                self.err(e.in_decl(&name));
            }
        }
    }

    fn no_layout_inside_itself(&self, t: TypeId, way: &mut Vec<TypeId>) -> R<()> {
        way.push(t);
        for part in self.prog.layout_of(t).into_iter().flat_map(|l| &l.parts) {
            let mut form = &part.form;
            while let Form::Array(of, _) | Form::Counted(of, _) = form {
                form = of;
            }
            let Form::Layout(inner) = form else { continue };
            if way.contains(inner) {
                let what = format!("`{}` would stand inside itself", self.prog.ty(*inner).info.name);
                return Err(wrong(part.span, what));
            }
            self.no_layout_inside_itself(*inner, way)?;
        }
        way.pop();
        Ok(())
    }

    fn place_layout(&mut self, t: TypeId) -> R<()> {
        let Some(l) = self.prog.layout_of(t) else { return Ok(()) };
        let info = &self.prog.ty(t).info;
        let too_large = |at: Span| wrong(at, "more bytes than a u64 counts");
        // Bytes so far, bits that stand behind them, and whether all before has one size.
        let (mut at, mut bits, mut fixed) = (0_u64, 0_u64, true);
        let mut first_bit = info.name_span;
        for part in &l.parts {
            if matches!(part.form, Form::Bits { .. }) {
                if bits == 0 {
                    first_bit = part.span;
                }
                if part.at.is_some() && bits % 8 != 0 {
                    return Err(wrong(part.span, "this begins inside a byte, and `@at` counts bytes"));
                }
            } else if !bits.is_multiple_of(8) {
                return Err(uneven(first_bit, bits));
            } else {
                at = at.checked_add(bits / 8).ok_or_else(|| too_large(part.span))?;
                bits = 0;
            }
            if let Some(says) = part.at {
                let stands = at + bits / 8;
                if !fixed {
                    return Err(wrong(part.span, "where this stands depends on the parts before it"));
                }
                if says != stands {
                    let what = format!("this stands at {stands}: no byte of a layout is without a name");
                    return Err(wrong(part.span, what).with_note("`_: Bytes[4]` takes room"));
                }
            }
            match &part.form {
                Form::Bits { width, .. } => {
                    bits += u64::from(*width);
                    if bits > MOST_BITS {
                        let what = format!("more than {MOST_BITS} bits that share bytes");
                        return Err(wrong(first_bit, what).with_note("let a run of them end at a whole byte"));
                    }
                    if bits % 8 == 0 {
                        (at, bits) = (at + bits / 8, 0);
                    }
                }
                Form::Rest | Form::Run(_) => fixed = false,
                Form::Counted(of, _) => {
                    self.one_size(of, part.span)?;
                    fixed = false;
                }
                form => {
                    let room = self.one_size(form, part.span)?;
                    at = at.checked_add(room).ok_or_else(|| too_large(part.span))?;
                }
            }
        }
        if !bits.is_multiple_of(8) {
            return Err(uneven(first_bit, bits));
        }
        let at = at + bits / 8;
        match l.size {
            Some(size) if fixed && size != at => {
                Err(wrong(info.name_span, format!("the parts come to {at} bytes, and `@size` says {size}")))
            }
            Some(size) if size < at => {
                Err(wrong(info.name_span, format!("the parts come to {at} bytes or more, and `@size` says {size}")))
            }
            _ => {
                let claim = self.claim_of_layout(t, at);
                if let Some(l) = self.prog.layouts.iter_mut().find(|l| l.ty == t) {
                    l.claim = claim;
                }
                Ok(())
            }
        }
    }

    /// The room of a part that has one size.
    fn one_size(&self, form: &Form, at: Span) -> R<u64> {
        let room = self
            .prog
            .room(form)
            .ok_or_else(|| wrong(at, "this layout is as large as its value: one inside another says its `@size`"))?;
        let items = if let Form::Array(_, n) = form { *n } else { 0 };
        if i128::from(items) > MOST_ITEMS {
            return Err(IrError::unsupported(at, format!("an array of more than {MOST_ITEMS} items")));
        }
        Ok(room)
    }

    /// `self.slots.size == self.nslots.int and 16 + self.slots.size * 2 + self.heap.size == 8192`, of a layout with
    /// parts whose room is open; `least` is what the others take.
    fn claim_of_layout(&mut self, t: TypeId, least: u64) -> Option<ClaimUse> {
        let l = self.prog.layout_of(t)?;
        let decl = self.prog.ty(t);
        let TypeDef::Record(fields) = &decl.def else { return None };
        let span = decl.info.name_span;
        let e = |kind| Expr::new(kind, span);
        let of = |recv: Expr, name: Name| e(ExprKind::Prop { recv: Box::new(recv), name });
        let part = |i: u32| of(e(ExprKind::Local("self".into())), fields[i as usize].name);
        let same = |a: Expr, b: Expr| e(ExprKind::Compare(Box::new(a), vec![(CmpOp::Eq, b)]));
        let mut asked = Vec::new();
        let mut all = e(ExprKind::Int(i128::from(least)));
        for x in l.parts.iter().filter(|x| x.form.is_open()) {
            let Some(i) = x.field else { continue };
            let mut room = of(part(i), "size".into());
            if let Form::Counted(_, count) | Form::Run(count) = &x.form {
                asked.push(same(room.clone(), of(part(*count), "int".into())));
            }
            if let Form::Counted(item, _) = &x.form {
                let each = e(ExprKind::Int(i128::from(self.prog.room(item)?)));
                room = e(ExprKind::Binary(BinOp::Mul, Box::new(room), Box::new(each)));
            }
            all = e(ExprKind::Binary(BinOp::Add, Box::new(all), Box::new(room)));
        }
        if let Some(size) = l.size.filter(|_| l.parts.iter().any(|x| x.form.is_open())) {
            asked.push(same(all, e(ExprKind::Int(i128::from(size)))));
        }
        let expr = asked.into_iter().reduce(|a, b| e(ExprKind::Binary(BinOp::And, Box::new(a), Box::new(b))))?;
        let id = ClaimId(next_id(self.prog.claims.len()));
        let claim = Claim { expr, module: decl.info.module, self_ty: Ty::Named(t, Vec::new()) };
        self.prog.claims.push(claim);
        Some(ClaimUse { id, args: Vec::new() })
    }
}

fn uneven(at: Span, bits: u64) -> IrError {
    wrong(at, format!("the bits from here on come to {bits}, which fill no whole byte"))
        .with_note(format!("`_: Bits[{}]` takes the others", 8 - bits % 8))
}
