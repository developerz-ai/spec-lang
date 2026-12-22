//! Whole numbers. The terms have no bound, and neither has the language; that a machine's 128 bits are enough is a claim
//! of its own ([`Kind::Fits`]), and no proof of another claim leans on it.

use super::{Encoder, FITS, Flow, R, Since, lost};
use crate::claim::{End, Kind};
use crate::term::Terms;
use spec_lang_lir::{LTy, Prim};
use spec_lang_proof::{Bank, Op, TermId};
use spec_lang_syntax::Span;

/// The largest power that is multiplied out.
const POWER: i128 = 8;

impl<'l> Encoder<'l> {
    pub(super) fn number(
        &mut self,
        fl: &mut Flow<'l>,
        op: Prim,
        args: &[TermId],
        types: &[LTy],
        ty: &LTy,
        span: Span,
    ) -> R {
        let name = op.name().trim_start_matches("int.");
        let sum = |s: &mut Self, fl: &mut Flow<'l>, t: TermId| {
            s.fits(fl, t, span, name)?;
            Ok(t)
        };
        match (op, args) {
            (Prim::IntAdd, &[a, b]) => {
                let t = self.terms.add(a, b)?;
                sum(self, fl, t)
            }
            (Prim::IntSub, &[a, b]) => {
                let t = self.terms.sub(a, b)?;
                sum(self, fl, t)
            }
            (Prim::IntNeg, &[a]) => {
                let t = self.terms.scale(-1, a)?;
                sum(self, fl, t)
            }
            (Prim::IntMul, &[a, b]) => {
                let t = self.product(a, b)?;
                sum(self, fl, t)
            }
            (Prim::IntPow, &[a, n]) => {
                let zero = self.terms.int(0)?;
                let least = self.terms.le(zero, n)?;
                let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: "`int.pow` does not apply".into() };
                self.claim(fl, least, Kind::Need, span, end, name)?;
                let t = match self.terms.number(n) {
                    Some(n @ 0..=POWER) => {
                        let mut t = self.terms.int(1)?;
                        for _ in 0..n {
                            t = self.product(t, a)?;
                        }
                        t
                    }
                    _ => self.primitive(op, args, types, ty)?,
                };
                sum(self, fl, t)
            }
            (Prim::IntMod, &[a, m]) => self.remainder(fl, a, m, types, ty, span),
            (Prim::IntDiv, _) => lost(span, "`/` on Int, which is an open choice"),
            (Prim::IntBand | Prim::IntBor | Prim::IntBxor | Prim::IntShl | Prim::IntShr, &[a, b]) => {
                let zero = self.terms.int(0)?;
                let both = [self.terms.le(zero, a)?, self.terms.le(zero, b)?];
                let both = self.terms.and(&both)?;
                let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: format!("`{}` does not apply", op.name()) };
                self.claim(fl, both, Kind::Need, span, end, name)?;
                let t = self.bits(op, a, b, both, types, ty)?;
                if op == Prim::IntShl { sum(self, fl, t) } else { Ok(t) }
            }
            (Prim::IntLt, &[a, b]) => Ok(self.terms.less(a, b)?),
            (Prim::IntLe, &[a, b]) => Ok(self.terms.le(a, b)?),
            (Prim::IntGt, &[a, b]) => Ok(self.terms.less(b, a)?),
            (Prim::IntGe, &[a, b]) => Ok(self.terms.le(b, a)?),
            (Prim::IntAbs, &[a]) => {
                let zero = self.terms.int(0)?;
                let (up, minus) = (self.terms.le(zero, a)?, self.terms.scale(-1, a)?);
                let t = self.terms.ite(up, a, minus)?;
                sum(self, fl, t)
            }
            (Prim::IntMin, &[a, b]) => self.lesser(a, b),
            (Prim::IntMax, &[a, b]) => self.greater(a, b),
            (Prim::IntClamp, &[x, lo, hi]) => {
                let ordered = self.terms.le(lo, hi)?;
                let end = End::Stop { code: "E-TYPE-MISMATCH", span, says: "`int.clamp` does not apply".into() };
                self.claim(fl, ordered, Kind::Need, span, end, name)?;
                let above = self.greater(x, lo)?;
                self.lesser(above, hi)
            }
            _ => lost(span, format!("`{}`", op.name())),
        }
    }

    fn lesser(&mut self, a: TermId, b: TermId) -> R {
        let less = self.terms.le(a, b)?;
        Ok(self.terms.ite(less, a, b)?)
    }

    fn greater(&mut self, a: TermId, b: TermId) -> R {
        let less = self.terms.le(a, b)?;
        Ok(self.terms.ite(less, b, a)?)
    }

    /// The number fits the machine's.
    pub(super) fn fits(&mut self, fl: &Flow<'l>, t: TermId, span: Span, name: &str) -> R<()> {
        let goal = self.terms.between(-FITS, t, FITS)?;
        let end = End::Stop { code: "E-RUNTIME", span, says: "an Int beyond".into() };
        self.claim(fl, goal, Kind::Fits, span, end, name)
    }

    /// Linear where one side is a constant, on each branch of a choice of constants; else a product nobody works out.
    fn product(&mut self, a: TermId, b: TermId) -> R {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(n) = self.terms.number(x) {
                return Ok(self.terms.scale(n, y)?);
            }
            let term = self.terms.op(x)?.clone();
            if term.op == Op::Ite
                && (self.terms.number(term.args[1]).is_some() || self.terms.number(term.args[2]).is_some())
            {
                let (then, els) = (self.product(term.args[1], y)?, self.product(term.args[2], y)?);
                return Ok(self.terms.ite(term.args[0], then, els)?);
            }
            if let Op::Scale(n) = term.op {
                let t = self.product(term.args[0], y)?;
                return Ok(self.terms.scale(n, t)?);
            }
        }
        let (a, b) = (a.min(b), a.max(b));
        let types = [LTy::Int, LTy::Int];
        let t = self.primitive(Prim::IntMul, &[a, b], &types, &LTy::Int)?;
        // The sign of a product, by the signs of its factors.
        let zero = self.terms.int(0)?;
        if a == b {
            let least = self.terms.le(zero, t)?;
            self.fact(least, Since::Always);
        }
        // Of factors from `p` and from `q` up, `(a - p) * (b - q)` is not negative; so of factors up to `p` and `q`; of
        // one from `p` up and the other to `q`, it is not above 0. For the ends that are stated somewhere of the two.
        for (p, p_up) in self.ends_of(a)? {
            for (q, q_up) in self.ends_of(b)? {
                let on = |s: &mut Self, x: TermId, end: i128, up: bool| -> R {
                    let end = s.terms.int(end)?;
                    Ok(if up { s.terms.le(end, x)? } else { s.terms.le(x, end)? })
                };
                let when = [on(self, a, p, p_up)?, on(self, b, q, q_up)?];
                let when = self.terms.and(&when)?;
                // `a * b - q * a - p * b + p * q`
                let Some(pq) = p.checked_mul(q) else { continue };
                let (qa, pb) = (self.terms.scale(q, a)?, self.terms.scale(p, b)?);
                let part = self.terms.sub(t, qa)?;
                let part = self.terms.sub(part, pb)?;
                let part = self.terms.add_int(part, pq)?;
                let sign = if p_up == q_up { self.terms.le(zero, part)? } else { self.terms.le(part, zero)? };
                let known = self.terms.implies(when, sign)?;
                self.fact(known, Since::Always);
            }
        }
        Ok(t)
    }

    /// Numbers worth asking whether `t` lies above or below them: 0, and those that facts compare it with.
    fn ends_of(&mut self, t: TermId) -> R<Vec<(i128, bool)>> {
        let mut out = vec![(0, true)];
        let mut seen = std::collections::BTreeSet::new();
        let mut work: Vec<TermId> = Vec::new();
        for entry in &self.log {
            if let super::Entry::Fact { term, .. } = entry {
                work.push(*term);
            }
        }
        work.extend(&self.path);
        while let Some(x) = work.pop() {
            if !seen.insert(x) || out.len() > 6 {
                continue;
            }
            let term = self.terms.op(x)?;
            match (&term.op, &term.args[..]) {
                (Op::Not, &[y]) => {
                    if let Some(n) = self.compared(y, t)?.and_then(|n| n.checked_add(1)) {
                        out.push((n, true));
                    } else {
                        work.push(y);
                    }
                }
                (Op::And | Op::Or, all) => work.extend(all),
                // What a type that can hold itself says of a value, under its name.
                (Op::Eq, &[a, b]) if self.terms.bank.sort_of(a)? == Bank::BOOL => work.extend([a, b]),
                (Op::Le, _) => out.extend(self.compared(x, t)?.map(|n| (n, false))),
                _ => {}
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// `n`, when the term is `t <= n`.
    fn compared(&self, x: TermId, t: TermId) -> R<Option<i128>> {
        let term = self.terms.op(x)?;
        Ok(match (&term.op, &term.args[..]) {
            (Op::Le, &[a, b]) if a == t => self.terms.number(b),
            _ => None,
        })
    }

    /// `a mod m`, which fails where `m` is 0.
    fn remainder(&mut self, fl: &mut Flow<'l>, a: TermId, m: TermId, types: &[LTy], ty: &LTy, span: Span) -> R {
        let zero = self.terms.int(0)?;
        let none = self.terms.eq(m, zero)?;
        let some = self.terms.not(none)?;
        self.or_fail(fl, some, Kind::Divisor, span, "mod")?;
        if fl.live == Terms::FALSE {
            return Ok(zero);
        }
        if let Some(m) = self.terms.number(m) {
            return Ok(self.terms.modulo(a, m)?);
        }
        let r = self.primitive(Prim::IntMod, &[a, m], types, ty)?;
        // It has the sign of the divisor and is nearer to 0.
        let (up, down) = (self.terms.less(zero, m)?, self.terms.less(m, zero)?);
        let above = [self.terms.le(zero, r)?, self.terms.less(r, m)?];
        let below = [self.terms.le(r, zero)?, self.terms.less(m, r)?];
        let (above, below) = (self.terms.and(&above)?, self.terms.and(&below)?);
        for (when, then) in [(up, above), (down, below)] {
            let known = self.terms.implies(when, then)?;
            self.fact(known, Since::Always);
        }
        // Of a number that is in the range already, it is the number.
        let itself = [self.terms.le(zero, a)?, self.terms.less(a, m)?];
        let itself = self.terms.and(&itself)?;
        let same = self.terms.eq(r, a)?;
        let same = self.terms.implies(itself, same)?;
        self.fact(same, Since::Always);
        Ok(r)
    }

    /// On two numbers from 0 up; `both` says that they are.
    fn bits(&mut self, op: Prim, a: TermId, b: TermId, both: TermId, types: &[LTy], ty: &LTy) -> R {
        let power = |n: i128| u32::try_from(n).ok().filter(|n| *n < 126).map(|n| 1i128 << n);
        if op == Prim::IntShl
            && let Some(by) = self.terms.number(b).and_then(power)
        {
            return Ok(self.terms.scale(by, a)?);
        }
        if op == Prim::IntBand {
            // The low bits of a number are its remainder.
            for (x, mask) in [(a, b), (b, a)] {
                if let Some(m) =
                    self.terms.number(mask).and_then(|m| m.checked_add(1)).filter(|m| *m > 0 && m & (m - 1) == 0)
                {
                    return Ok(self.terms.modulo(x, m)?);
                }
            }
        }
        let t = self.primitive(op, &[a, b], types, ty)?;
        let zero = self.terms.int(0)?;
        let mut known = vec![self.terms.le(zero, t)?];
        match op {
            Prim::IntBand => known.extend([self.terms.le(t, a)?, self.terms.le(t, b)?]),
            Prim::IntBor => {
                let sum = self.terms.add(a, b)?;
                known.extend([self.terms.le(a, t)?, self.terms.le(b, t)?, self.terms.le(t, sum)?]);
            }
            Prim::IntBxor => {
                let sum = self.terms.add(a, b)?;
                known.push(self.terms.le(t, sum)?);
            }
            Prim::IntShl => known.push(self.terms.le(a, t)?),
            Prim::IntShr => {
                known.push(self.terms.le(t, a)?);
                if let Some(by) = self.terms.number(b).and_then(power) {
                    // `a` is `by` times the result, and a rest.
                    let (whole, rest) = (self.terms.scale(by, t)?, self.terms.modulo(a, by)?);
                    let whole = self.terms.add(whole, rest)?;
                    known.push(self.terms.eq(a, whole)?);
                }
            }
            _ => {}
        }
        let known = self.terms.and(&known)?;
        let known = self.terms.implies(both, known)?;
        self.fact(known, Since::Always);
        Ok(t)
    }
}
