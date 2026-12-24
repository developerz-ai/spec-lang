//! `encode` and `decode` of a layout, as the functions their author would write: `u32.of_bytes(b.drop(4).take(4),
//! little)`. So nobody behind the lowering knows how a value stands as bytes, and the two are inverses because each
//! reads this file's one order of the parts.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::name::Name;
use crate::native::ExpandOp;
use crate::num::Word;
use crate::number::{Change, change_expr, change_lambda};
use crate::program::*;
use crate::ty::{ClaimUse, Ty, TyArg};
use spec_lang_syntax::Span;

/// What a value fails with that is no such layout.
const BAD: &str = "BadLayout";

impl Lowerer {
    /// Pass 7: the body of `encode` or `decode`, a member of the layout `t`.
    pub(in crate::lower::decl) fn codec(&mut self, t: TypeId, op: ExpandOp) -> R<(Body, Vec<ErrorRef>)> {
        let span = self.prog.ty(t).info.name_span;
        let Some(layout) = self.prog.layout_of(t) else {
            return Err(IrError::error("E-KIND-FORM", span, "only a layout stands for bytes"));
        };
        let TypeDef::Record(fields) = &self.prog.ty(t).def else { return Err(IrError::unsupported(span, "a layout")) };
        let names = fields.iter().map(|f| f.name).chain([Name::new("b"), Name::new("x")]).collect();
        let mut code = Code { span, little: layout.little, taken: names, stmts: Vec::new() };
        let fails = if op == ExpandOp::Encode {
            self.encode(&mut code, layout, fields);
            Vec::new()
        } else {
            let (parts, size) = (layout.parts.clone(), layout.size);
            let fields: Vec<(Name, Ty)> = fields.iter().map(|f| (f.name, f.ty.clone())).collect();
            let least = layout.least(&self.prog).unwrap_or(0);
            self.decode(&mut code, t, &parts, &fields, size, least)?;
            vec![code.bad()]
        };
        let block = Expr::new(ExprKind::Block(Block { stmts: code.stmts, span }), span);
        Ok((Body::Define(block), fails))
    }

    /// `return x.crc.to_bytes(little) + ..;`
    fn encode(&self, code: &mut Code, layout: &LayoutDecl, fields: &[Field]) {
        let mut out: Option<Expr> = None;
        for run in runs(&layout.parts) {
            let of = |i: u32| (local("x"), fields[i as usize].name);
            let bytes = match run {
                Run::One(part) => match part.field {
                    None => code.zeros(self.prog.room(&part.form).unwrap_or(0)),
                    Some(i) => {
                        let (x, name) = of(i);
                        let value = code.prop(code.at(x), name);
                        self.write(code, &part.form, value)
                    }
                },
                Run::Bits(parts) => {
                    let mut number: Option<Expr> = None;
                    for (part, low) in placed(&parts, code.little) {
                        let (Some(i), Form::Bits { is_bool, .. }) = (part.field, &part.form) else { continue };
                        let (x, name) = of(i);
                        let mut value = code.prop(code.at(x), name);
                        if *is_bool {
                            let (then, els) = (Box::new(code.int(1)), Box::new(code.int(0)));
                            value = code.at(ExprKind::If { cond: Box::new(value), then, els });
                        }
                        if low > 0 {
                            value = code.binary(BinOp::Mul, value, code.int(1 << low));
                        }
                        number = Some(match number {
                            Some(n) => code.binary(BinOp::Add, n, value),
                            None => value,
                        });
                    }
                    let bytes = width(&parts) / 8;
                    match number {
                        None => code.zeros(bytes),
                        Some(n) => {
                            let word = word_for(bytes);
                            let n = code.call(Callee::Word(word), vec![n]);
                            let all = code.method(n, "to_bytes", vec![self.endian(code)]);
                            let more = u64::from(word.bits() / 8) - bytes;
                            match (more, code.little) {
                                (0, _) => all,
                                (_, true) => code.method(all, "take", vec![code.int(bytes)]),
                                (_, false) => code.method(all, "drop", vec![code.int(more)]),
                            }
                        }
                    }
                }
            };
            out = Some(match out {
                Some(before) => code.binary(BinOp::Add, before, bytes),
                None => bytes,
            });
        }
        let out = out.unwrap_or_else(|| code.zeros(0));
        code.push(StmtKind::Return(Some(out)));
    }

    /// The bytes of `value`; what takes a loop goes before.
    fn write(&self, code: &mut Code, form: &Form, value: Expr) -> Expr {
        match form {
            Form::Word(_) => code.method(value, "to_bytes", vec![self.endian(code)]),
            Form::Bool => {
                let [then, els] = [1, 0].map(|b| Box::new(code.at(ExprKind::Lit(Lit::Bytes(vec![b])))));
                code.at(ExprKind::If { cond: Box::new(value), then, els })
            }
            Form::Bytes(_) | Form::Run(_) | Form::Rest | Form::Bits { .. } => value,
            Form::Layout(t) => match self.codec_of(*t, "encode") {
                Some(f) => code.call(Callee::Fn(f), vec![value]),
                None => value,
            },
            Form::Array(of, _) | Form::Counted(of, _) => {
                let (out, item) = (code.fresh("bytes"), code.fresh("item"));
                let none = code.zeros(0);
                code.push(StmtKind::Let { name: out, mutable: true, ty: None, value: none });
                let around = std::mem::take(&mut code.stmts);
                let bytes = self.write(code, of, code.at(ExprKind::Local(item)));
                let more = code.binary(BinOp::Add, code.at(ExprKind::Local(out)), bytes);
                code.push(StmtKind::Assign { place: code.place(out, Vec::new()), value: more });
                let stmts = std::mem::replace(&mut code.stmts, around);
                let body = Block { stmts, span: code.span };
                code.push(StmtKind::For { var: item, iter: value, body });
                code.at(ExprKind::Local(out))
            }
        }
    }

    /// Each part out of `b`, whose size is asked before anything in it is read.
    fn decode(
        &mut self,
        code: &mut Code,
        t: TypeId,
        parts: &[Part],
        fields: &[(Name, Ty)],
        size: Option<u64>,
        least: u64,
    ) -> R<()> {
        let is_open = parts.iter().any(|p| p.form.is_open());
        let has = code.prop(code.at(local("b")), "size".into());
        let (op, asked) =
            if is_open && size.is_none() { (CmpOp::Lt, least) } else { (CmpOp::Ne, size.unwrap_or(least)) };
        let asked = code.int(asked);
        code.refuse(code.compare(op, has.clone(), asked));
        let mut read = Vec::new();
        // Where the next part begins: bytes that are known, and the room of each counted part before it.
        let (mut at, mut open) = (0_u64, Vec::new());
        for run in runs(parts) {
            let begins = code.sum(at, &open);
            match run {
                Run::One(part) => {
                    let mut room = self.prog.room(&part.form).map(|n| code.int(n));
                    if let Form::Counted(_, count) | Form::Run(count) = &part.form {
                        let each = if let Form::Counted(of, _) = &part.form { self.prog.room(of) } else { Some(1) };
                        let each = each.unwrap_or(0);
                        let n = code.prop(code.at(ExprKind::Local(read_name(&read, *count))), "int".into());
                        let takes = code.binary(BinOp::Mul, n, code.int(each));
                        open.push(takes.clone());
                        code.refuse(code.compare(CmpOp::Lt, has.clone(), code.sum(at, &open)));
                        room = Some(takes);
                    }
                    at += self.prog.room(&part.form).unwrap_or(0);
                    let Some(i) = part.field else { continue };
                    let (name, ty) = &fields[i as usize];
                    let from = code.behind(code.at(local("b")), begins);
                    let bytes = match room {
                        Some(n) => code.method(from, "take", vec![n]),
                        None => from,
                    };
                    let count = if let Form::Counted(_, c) = &part.form { Some(read_name(&read, *c)) } else { None };
                    let value = self.read(code, &part.form, ty, bytes, count)?;
                    read.push(self.keep(code, *name, ty, value)?);
                }
                Run::Bits(parts) => {
                    let (bits, bytes) = (width(&parts), width(&parts) / 8);
                    at += bytes;
                    if parts.iter().all(|p| p.field.is_none()) {
                        continue;
                    }
                    let word = word_for(bytes);
                    let from = code.behind(code.at(local("b")), begins);
                    let mut stand = code.method(from, "take", vec![code.int(bytes)]);
                    let more = code.zeros(u64::from(word.bits() / 8) - bytes);
                    if u64::from(word.bits()) != bits {
                        let (a, b) = if code.little { (stand, more) } else { (more, stand) };
                        stand = code.binary(BinOp::Add, a, b);
                    }
                    let number = code.call(Callee::OnType(word, OnType::OfBytes), vec![stand, self.endian(code)]);
                    let number = code.prop(number, "int".into());
                    let all = code.fresh("bits");
                    code.push(StmtKind::Let { name: all, mutable: false, ty: None, value: number });
                    for (part, low) in placed(&parts, code.little) {
                        let (Some(i), Form::Bits { width, is_bool }) = (part.field, &part.form) else { continue };
                        let mut value = code.at(ExprKind::Local(all));
                        if low > 0 {
                            value = code.binary(BinOp::Shr, value, code.int(low));
                        }
                        if low + u64::from(*width) < bits {
                            let mask = code.at(ExprKind::Int((1_i128 << width) - 1));
                            value = code.binary(BinOp::Band, value, mask);
                        }
                        if *is_bool {
                            value = code.compare(CmpOp::Eq, value, code.int(1));
                        }
                        let (name, ty) = &fields[i as usize];
                        read.push(self.keep(code, *name, ty, value)?);
                    }
                }
            }
        }
        if is_open && size.is_none() && parts.last().is_some_and(|p| p.form != Form::Rest) {
            code.refuse(code.compare(CmpOp::Ne, has, code.sum(at, &open)));
        }
        let args = read.into_iter().map(|name| code.at(ExprKind::Local(name))).collect();
        let whole = code.call(Callee::Record(t), args);
        code.push(StmtKind::Return(Some(whole)));
        Ok(())
    }

    /// The value that `bytes` are; what has to be asked or done first goes before.
    fn read(&mut self, code: &mut Code, form: &Form, ty: &Ty, bytes: Expr, count: Option<Name>) -> R<Expr> {
        Ok(match form {
            Form::Word(w) => code.call(Callee::OnType(*w, OnType::OfBytes), vec![bytes, self.endian(code)]),
            Form::Bool => {
                let byte = code.call(Callee::OnType(Word::U8, OnType::OfBytes), vec![bytes, self.endian(code)]);
                let name = code.fresh("byte");
                code.push(StmtKind::Let { name, mutable: false, ty: None, value: byte });
                let byte = code.at(ExprKind::Local(name));
                code.refuse(code.compare(CmpOp::Gt, byte.clone(), code.int(1)));
                code.compare(CmpOp::Eq, byte, code.int(1))
            }
            Form::Bytes(_) | Form::Run(_) | Form::Rest | Form::Bits { .. } => bytes,
            Form::Layout(t) => match self.codec_of(*t, "decode") {
                Some(f) => code.call(Callee::Fn(f), vec![bytes]),
                None => bytes,
            },
            Form::Array(of, n) => self.read_items(code, of, ty, bytes, Items::Fixed(*n))?,
            Form::Counted(of, _) => match count {
                Some(count) => self.read_items(code, of, ty, bytes, Items::Counted(count))?,
                None => bytes,
            },
        })
    }

    /// A loop over the items: into an array that begins as its first one everywhere, or into a list that grows.
    fn read_items(&mut self, code: &mut Code, of: &Form, ty: &Ty, bytes: Expr, items: Items) -> R<Expr> {
        let (whole, item) = self.items_of(ty);
        let each = self.prog.room(of).unwrap_or(0);
        if let Items::Fixed(0) = items {
            return Ok(code.at(ExprKind::List(Vec::new())));
        }
        let (all, out, i, one) = (code.fresh("all"), code.fresh("items"), code.fresh("i"), code.fresh("item"));
        code.push(StmtKind::Let { name: all, mutable: false, ty: None, value: bytes });
        let at = |code: &Code, from: Expr| {
            let from = code.behind(code.at(ExprKind::Local(all)), from);
            code.method(from, "take", vec![code.int(each)])
        };
        let (lo, hi, start) = match items {
            Items::Fixed(n) => {
                let bytes = at(code, code.int(0));
                let first = self.read(code, of, &item, bytes, None)?;
                let name = code.fresh("first");
                let first = self.keep(code, name, &item, first)?;
                let first = Box::new(code.at(ExprKind::Local(first)));
                (code.int(1), code.int(n), code.at(ExprKind::ArrayFill(first)))
            }
            Items::Counted(count) => {
                let n = code.prop(code.at(ExprKind::Local(count)), "int".into());
                (code.int(0), n, code.at(ExprKind::List(Vec::new())))
            }
        };
        code.push(StmtKind::Let { name: out, mutable: true, ty: Some(whole.clone()), value: start });
        let around = std::mem::take(&mut code.stmts);
        let from = code.binary(BinOp::Mul, code.at(ExprKind::Local(i)), code.int(each));
        let bytes = at(code, from);
        let value = self.read(code, of, &item, bytes, None)?;
        let value = self.keep(code, one, &item, value)?;
        let value = code.at(ExprKind::Local(value));
        code.push(match items {
            Items::Fixed(_) => {
                let place = code.typed_place(out, whole, vec![PlaceStep::Index(code.at(ExprKind::Local(i)))]);
                StmtKind::Assign { place, value }
            }
            Items::Counted(_) => {
                StmtKind::Mutate { place: code.typed_place(out, whole, Vec::new()), op: MutOp::Push, args: vec![value] }
            }
        });
        let stmts = std::mem::replace(&mut code.stmts, around);
        let iter = code.at(ExprKind::Range { lo: Box::new(lo), hi: Box::new(hi), inclusive: false });
        code.push(StmtKind::For { var: i, iter, body: Block { stmts, span: code.span } });
        Ok(code.at(ExprKind::Local(out)))
    }

    /// `ty` without the claims on all of it, and what its items are.
    fn items_of(&self, ty: &Ty) -> (Ty, Ty) {
        match ty {
            Ty::Array(of, _) | Ty::List(of) => (ty.clone(), (**of).clone()),
            Ty::Where(of, _) => self.items_of(of),
            Ty::Named(t, args) => match &self.prog.ty(*t).def {
                TypeDef::Alias(of) => self.items_of(&of.subst(args)),
                _ => (ty.clone(), Ty::Unit),
            },
            _ => (ty.clone(), Ty::Unit),
        }
    }

    /// `let name = value;`, and a refusal where a claim of `ty` is false of it. The name it got.
    fn keep(&mut self, code: &mut Code, name: Name, ty: &Ty, value: Expr) -> R<Name> {
        let name = if name == "b" { code.fresh("b") } else { name };
        code.push(StmtKind::Let { name, mutable: false, ty: None, value });
        let mut claims = Vec::new();
        self.claims_of(ty, &mut claims);
        for c in claims {
            let holds = self.claim_of(&c, name, code.span)?;
            code.refuse(code.at(ExprKind::Unary(UnOp::Not, Box::new(holds))));
        }
        Ok(name)
    }

    /// The claims that a value of `ty` as a whole meets, the innermost first; those of its items are asked of each.
    fn claims_of(&self, ty: &Ty, out: &mut Vec<ClaimUse>) {
        match ty {
            Ty::Where(of, claim) => {
                self.claims_of(of, out);
                out.push(claim.clone());
            }
            Ty::Named(t, args) => {
                if let TypeDef::Alias(of) = &self.prog.ty(*t).def {
                    self.claims_of(&of.subst(args), out);
                }
            }
            _ => {}
        }
    }

    /// The claim with `name` in the place of `self`: an expression of its own, each lambda in it too.
    fn claim_of(&mut self, c: &ClaimUse, name: Name, span: Span) -> R<Expr> {
        if c.args.iter().any(|a| !matches!(a, TyArg::Ty(Ty::Param(_)))) {
            let what = "a part of a layout has no type with type arguments and a claim";
            return Err(IrError::error("E-LAYOUT", span, what)
                .with_note("declare the type for this part alone: `type Port = u16 where self > 0;`"));
        }
        let mut e = self.prog.claim(c.id).expr.clone();
        let mut renamed = Renamed { name, base: self.prog.lambdas.len(), met: Vec::new() };
        change_expr(&mut e, &mut renamed);
        let mut done = 0;
        while let Some(id) = renamed.met.get(done).copied() {
            let mut lambda = self.prog.lambda(id).clone();
            change_lambda(&mut lambda, &mut renamed);
            self.prog.lambdas.push(lambda);
            done += 1;
        }
        Ok(e)
    }

    /// `encode` or `decode` of another layout.
    fn codec_of(&self, t: TypeId, name: &str) -> Option<FnId> {
        match self.prog.members.get(&(t, name.to_string()))? {
            DeclRef::Fn(f) => Some(*f),
            _ => None,
        }
    }

    /// `little` or `big`, of core's `Endian`.
    fn endian(&self, code: &Code) -> Expr {
        code.at(ExprKind::Variant { ty: self.prog.core.ids.endian, tag: u32::from(!code.little) })
    }
}

/// What a claim is written with, each `self` another local, and each lambda a new one.
struct Renamed {
    name: Name,
    /// The lambdas met; the copy of the `n`-th is `base + n`.
    met: Vec<LambdaId>,
    base: usize,
}

impl Change for Renamed {
    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Local(name) if *name == "self" => *name = self.name,
            ExprKind::Lambda(id) => {
                let copy = LambdaId(next_id(self.base + self.met.len()));
                self.met.push(std::mem::replace(id, copy));
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
enum Items {
    /// Of an array.
    Fixed(u64),
    /// Of a list: as many as this local says.
    Counted(Name),
}

/// Parts that are read and written together.
enum Run<'p> {
    One(&'p Part),
    /// Bits, up to the first whole byte.
    Bits(Vec<&'p Part>),
}

fn runs(parts: &[Part]) -> Vec<Run<'_>> {
    let mut out = Vec::new();
    let mut bits: Vec<&Part> = Vec::new();
    for part in parts {
        if !matches!(part.form, Form::Bits { .. }) {
            out.push(Run::One(part));
            continue;
        }
        bits.push(part);
        if width(&bits).is_multiple_of(8) {
            out.push(Run::Bits(std::mem::take(&mut bits)));
        }
    }
    out
}

/// How many bits they are.
fn width(parts: &[&Part]) -> u64 {
    parts.iter().map(|p| if let Form::Bits { width, .. } = p.form { u64::from(width) } else { 0 }).sum()
}

/// Each part of a run with the place of its lowest bit: the first has the lowest bits of a little number, and the
/// highest of a big one.
fn placed<'p>(parts: &[&'p Part], little: bool) -> Vec<(&'p Part, u64)> {
    let all = width(parts);
    let mut before = 0;
    let place = |part: &&'p Part| {
        let own = width(&[part]);
        let low = if little { before } else { all - before - own };
        before += own;
        (*part, low)
    };
    parts.iter().map(place).collect()
}

/// The smallest unsigned word of at least so many bytes.
fn word_for(bytes: u64) -> Word {
    match bytes {
        0..=1 => Word::U8,
        2 => Word::U16,
        3..=4 => Word::U32,
        _ => Word::U64,
    }
}

fn local(name: &str) -> ExprKind {
    ExprKind::Local(Name::new(name))
}

/// What the field at `i` was read into: every field before a part has been.
fn read_name(read: &[Name], i: u32) -> Name {
    read.get(i as usize).copied().unwrap_or_else(|| Name::new("b"))
}

/// The body being written: everything in it stands where the layout has its name.
struct Code {
    span: Span,
    little: bool,
    taken: Vec<Name>,
    stmts: Vec<Stmt>,
}

impl Code {
    fn at(&self, kind: ExprKind) -> Expr {
        Expr::new(kind, self.span)
    }

    fn push(&mut self, kind: StmtKind) {
        self.stmts.push(Stmt { kind, span: self.span });
    }

    /// A name that nothing in the function has.
    fn fresh(&mut self, base: &str) -> Name {
        let numbered = |n: usize| if n == 0 { base.to_string() } else { format!("{base}_{}", n + 1) };
        let name = (0..).map(numbered).map(Name::from).find(|n| !self.taken.contains(n));
        let name = name.unwrap_or_else(|| Name::new(base));
        self.taken.push(name);
        name
    }

    fn int(&self, n: u64) -> Expr {
        self.at(ExprKind::Int(i128::from(n)))
    }

    fn zeros(&self, n: u64) -> Expr {
        self.at(ExprKind::Lit(Lit::Bytes(vec![0; usize::try_from(n).unwrap_or(0)])))
    }

    fn prop(&self, recv: Expr, name: Name) -> Expr {
        self.at(ExprKind::Prop { recv: Box::new(recv), name })
    }

    fn method(&self, recv: Expr, name: &str, args: Vec<Expr>) -> Expr {
        let args = args.into_iter().map(|value| Arg { name: None, value, span: self.span }).collect();
        self.at(ExprKind::Method { recv: Box::new(recv), name: Name::new(name), args })
    }

    fn call(&self, callee: Callee, args: Vec<Expr>) -> Expr {
        self.at(ExprKind::Call { callee, targs: Vec::new(), args: Args::positional(args) })
    }

    fn binary(&self, op: BinOp, a: Expr, b: Expr) -> Expr {
        self.at(ExprKind::Binary(op, Box::new(a), Box::new(b)))
    }

    fn compare(&self, op: CmpOp, a: Expr, b: Expr) -> Expr {
        self.at(ExprKind::Compare(Box::new(a), vec![(op, b)]))
    }

    /// `known + ..`.
    fn sum(&self, known: u64, open: &[Expr]) -> Expr {
        open.iter().cloned().fold(self.int(known), |sum, x| self.binary(BinOp::Add, sum, x))
    }

    /// `bytes.drop(at)`, or all of them.
    fn behind(&self, bytes: Expr, at: Expr) -> Expr {
        if matches!(at.kind, ExprKind::Int(0)) { bytes } else { self.method(bytes, "drop", vec![at]) }
    }

    fn place(&self, name: Name, path: Vec<PlaceStep>) -> Place {
        Place { root: PlaceRoot::Local { name, ty: None }, path, span: self.span }
    }

    fn typed_place(&self, name: Name, ty: Ty, path: Vec<PlaceStep>) -> Place {
        Place { root: PlaceRoot::Local { name, ty: Some(ty) }, path, span: self.span }
    }

    fn bad(&self) -> ErrorRef {
        ErrorRef { name: BAD.into(), ty: None, span: self.span }
    }

    /// `if cond { fail BadLayout; }`
    fn refuse(&mut self, cond: Expr) {
        let fail = self.at(ExprKind::Fail(Failure { error: self.bad(), args: Args::default() }));
        let then = Block { stmts: vec![Stmt { kind: StmtKind::Expr(fail), span: self.span }], span: self.span };
        self.push(StmtKind::If { cond, then, els: None });
    }
}
