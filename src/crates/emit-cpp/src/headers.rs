//! What stands in which header, in an order C++ accepts: a declaration after all that its text there names. Modules whose
//! headers would include each other have one for all of them, and a default that would need its own declaration, or that
//! leaves itself out in a call, is a function of its own.

use crate::decls::ModuleDecls;
use crate::emit::{Declared, Fx, Gen, machine_param};
use crate::reach::Reach;
use spec_lang_ir::{ConstId, FnId, ModuleId, TypeId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{DTy, Field, LTy, Lir, Param, TypeDef, walk};
use std::collections::BTreeSet;
use std::fmt::Write;

/// One declaration of a header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Type(TypeId),
    Const(usize),
    Fn(usize),
    Rule(usize),
}

impl Item {
    pub fn module(self, lir: &Lir) -> ModuleId {
        match self {
            Item::Type(t) => lir.ty(t).info.module,
            Item::Const(i) => lir.consts[i].info.module,
            Item::Fn(i) => lir.fns[i].info.module,
            Item::Rule(i) => lir.rules[i].info.module,
        }
    }

    fn all(decls: &ModuleDecls) -> impl Iterator<Item = Item> {
        let types = decls.types.iter().map(|t| Item::Type(*t));
        let consts = decls.consts.iter().map(|i| Item::Const(*i));
        let fns = decls.fns.iter().map(|i| Item::Fn(*i));
        types.chain(consts).chain(fns).chain(decls.rules.iter().map(|i| Item::Rule(*i)))
    }
}

/// What one header declares.
#[derive(Debug, Default)]
pub struct Header {
    pub items: Vec<Item>,
    /// The types it names before it defines them: those that hold each other have no order.
    pub early: Vec<TypeId>,
    pub reach: Reach,
}

/// The headers of a program.
#[derive(Debug, Default)]
pub struct Headers {
    /// Per module: the one whose header has its declarations.
    home: Vec<ModuleId>,
    of: Vec<Header>,
}

impl Headers {
    pub fn home(&self, m: ModuleId) -> ModuleId {
        self.home[m.index()]
    }

    /// The header that has the declarations of `m`.
    pub fn of(&self, m: ModuleId) -> &Header {
        &self.of[self.home(m).index()]
    }
}

/// A default that is a function of its own.
#[derive(Debug)]
pub struct Apart<'a> {
    owner: Item,
    pub module: ModuleId,
    pub name: String,
    default: &'a Expr,
    /// The parameters before it that it reads.
    pub reads: Vec<&'a Param>,
    ty: Gives<'a>,
}

#[derive(Clone, Copy, Debug)]
enum Gives<'a> {
    Param(&'a LTy),
    Field(&'a DTy),
}

/// Every default of the program that some call or constructor may leave out, with the parameters before it.
fn defaults(lir: &Lir) -> Vec<(Item, &str, &Expr, &[Param], Gives<'_>)> {
    let mut all = Vec::new();
    let fns = (0..).map(Item::Fn).zip(lir.fns.iter().map(|d| &d.params));
    for (owner, ps) in fns.chain((0..).map(Item::Rule).zip(lir.rules.iter().map(|d| &d.params))) {
        for (i, p) in ps.iter().enumerate() {
            all.extend(p.default.as_ref().map(|d| (owner, p.name.as_str(), d, &ps[..i], Gives::Param(&p.ty))));
        }
    }
    for (t, d) in (0..).map(TypeId).zip(&lir.types).filter(|(_, d)| d.view_of.is_none()) {
        for f in fields(&d.def) {
            let owner = Item::Type(t);
            all.extend(f.default.as_ref().map(|d| (owner, f.name.as_str(), d, &[][..], Gives::Field(&f.check))));
        }
    }
    all
}

/// The fields of a record, or of every variant of a sum.
pub fn fields(def: &TypeDef) -> Vec<&Field> {
    match def {
        TypeDef::Record { fields } => fields.iter().collect(),
        TypeDef::Sum { variants } => variants.iter().flat_map(|v| &v.fields).collect(),
        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
    }
}

/// The defaults that are printed where `e` is, or looked at to print it: those of a call that leaves one out.
fn left_out<'a>(lir: &'a Lir, e: &'a Expr) -> Vec<&'a Expr> {
    let mut found = Vec::new();
    walk::exprs(e, &mut |x| {
        let (args, params) = match &x.kind {
            ExprKind::CallFn { func, args } => (args, &lir.func(*func).params),
            ExprKind::CallRule { rule, args } => (args, &lir.rule(*rule).params),
            ExprKind::Construct { ty, tag, args } => {
                let of = match (&lir.ty(*ty).def, tag) {
                    (TypeDef::Record { fields }, _) => fields.as_slice(),
                    (TypeDef::Sum { variants }, Some(tag)) => &variants[*tag as usize].fields,
                    _ => &[],
                };
                found.extend(args.iter().zip(of).filter(|(a, _)| a.is_none()).filter_map(|(_, f)| f.default.as_ref()));
                return;
            }
            _ => return,
        };
        if args.iter().any(Option::is_none) {
            found.extend(params.iter().filter_map(|p| p.default.as_ref()));
        }
    });
    found
}

/// Whether a default comes back to itself through what calls in it leave out.
fn leaves_itself_out(lir: &Lir, default: &Expr) -> bool {
    let mut seen = BTreeSet::new();
    let mut next = left_out(lir, default);
    while let Some(d) = next.pop() {
        if std::ptr::eq(d, default) {
            return true;
        }
        if seen.insert(std::ptr::from_ref(d)) {
            next.extend(left_out(lir, d));
        }
    }
    false
}

impl<'a> Gen<'a> {
    /// A default that leaves itself out would be printed without end where it is left out.
    pub(crate) fn set_circles(&mut self) {
        let circles = defaults(self.lir).into_iter().filter(|(_, _, d, ..)| leaves_itself_out(self.lir, d));
        let circles: Vec<_> = circles.map(|(_, _, d, ..)| std::ptr::from_ref(d)).collect();
        self.set_apart(&circles);
    }

    /// Finds the header of every declaration, and the defaults that cannot stand in theirs.
    pub(crate) fn set_headers(&mut self) {
        loop {
            let mut knots = Vec::new();
            let headers = headers(self, &mut knots);
            if knots.is_empty() {
                self.headers = headers;
                return;
            }
            self.set_apart(&knots);
        }
    }

    fn set_apart(&mut self, which: &[*const Expr]) {
        for (owner, name, default, before, ty) in defaults(self.lir) {
            let key = std::ptr::from_ref(default);
            if !which.contains(&key) || self.apart.contains_key(&key) {
                continue;
            }
            let own = match owner {
                Item::Type(t) => &self.lir.ty(t).info,
                Item::Const(i) => &self.lir.consts[i].info,
                Item::Fn(i) => &self.lir.fns[i].info,
                Item::Rule(i) => &self.lir.rules[i].info,
            };
            let name = self.names.helper(own.module, &format!("{}_{name}", own.name));
            let read = walk::locals(default).read;
            let reads = before.iter().filter(|p| read.contains(&p.name)).collect();
            self.apart.insert(key, Apart { owner, module: own.module, name, default, reads, ty });
        }
    }

    pub fn is_apart(&self, default: &Expr) -> bool {
        self.apart(default).is_some()
    }

    pub fn apart(&self, e: &Expr) -> Option<&Apart<'a>> {
        self.apart.get(&std::ptr::from_ref(e))
    }

    /// The functions that are defaults of `owner`: declarations, which stand before its own, and definitions.
    pub fn aparts(&self, owner: Item) -> (String, String) {
        let (mut decls, mut defs) = (String::new(), String::new());
        for a in self.apart.values().filter(|a| a.owner == owner) {
            let ctx = self.needs_ctx(a.default);
            let mut fx = Fx::new(self, ctx.then_some("ctx"), a.default.span);
            let mut params: Vec<String> = ctx.then(machine_param).into_iter().collect();
            for p in &a.reads {
                let Declared { mark, name, .. } = fx.declare(&p.name);
                params.push(format!("{mark}{} {name}", self.param_dty(&p.ty, &p.check)));
            }
            let ty = match a.ty {
                Gives::Param(t) => self.ty(t),
                Gives::Field(t) => self.dty(t),
            };
            let value = fx.opened(a.default);
            let head = format!("{ty} {}({})", a.name, params.join(", "));
            decls.push_str(&fx.resolve(&format!("{head};\n")).replace("[[maybe_unused]] ", ""));
            // It can come back to itself: a recursion without end stops with E-RUNTIME.
            let text = format!("{head} {{\nconst rt::Call call;\nreturn {value};\n}}\n\n");
            defs.push_str(&fx.resolve(&text));
        }
        (decls, defs)
    }
}

/// What a declaration needs declared before it in its own header.
struct Needs<'g, 'a> {
    g: &'g Gen<'a>,
    items: Vec<Need>,
    hard: bool,
    by: Option<*const Expr>,
}

struct Need {
    item: Item,
    /// Whether C++ needs it complete or only declared: behind a collection or a box.
    hard: bool,
    /// The default that names it.
    by: Option<*const Expr>,
}

impl Needs<'_, '_> {
    fn push(&mut self, item: Item) {
        self.items.push(Need { item, hard: self.hard, by: self.by });
    }

    fn dty(&mut self, d: &DTy) {
        match d {
            DTy::Named(t) => {
                self.push(Item::Type(*t));
                // Another name is as complete as what it names.
                let d = self.g.lir.ty(*t);
                match (&d.def, d.view_of) {
                    (_, Some(of)) => self.push(Item::Type(of)),
                    (TypeDef::Alias { of }, None) => self.dty(of),
                    _ => {}
                }
            }
            DTy::Option(t) | DTy::Array(t, _) | DTy::Where(t, _) | DTy::Len { of: t, .. } => self.dty(t),
            DTy::List(t) | DTy::Set(t) => {
                let hard = std::mem::replace(&mut self.hard, false);
                self.dty(t);
                self.hard = hard;
            }
            DTy::Map(k, v) => {
                let hard = std::mem::replace(&mut self.hard, false);
                self.dty(k);
                self.dty(v);
                self.hard = hard;
            }
            DTy::Tuple(ts) => ts.iter().for_each(|t| self.dty(t)),
            DTy::Unchecked(t) => self.lty(t),
            _ => {}
        }
    }

    fn lty(&mut self, t: &LTy) {
        match t {
            LTy::Named(id) => self.push(Item::Type(*id)),
            LTy::Option(t) | LTy::List(t) | LTy::Array(t, _) | LTy::Set(t) => self.lty(t),
            LTy::Map(k, v) => {
                self.lty(k);
                self.lty(v);
            }
            LTy::Tuple(ts) => ts.iter().for_each(|t| self.lty(t)),
            LTy::Func(ps, r) => {
                ps.iter().for_each(|t| self.lty(t));
                self.lty(r);
            }
            _ => {}
        }
    }

    /// An expression printed in the header: a constant's value, or a default that does not stand apart.
    fn expr(&mut self, e: &Expr) {
        let mut found = Vec::new();
        let mut types = Vec::new();
        walk::exprs(e, &mut |x| {
            types.push(x.ty.clone());
            match &x.kind {
                ExprKind::CallFn { func, .. } => found.push(Item::Fn(func.index())),
                ExprKind::CallRule { rule, .. } => found.push(Item::Rule(rule.index())),
                ExprKind::Const(c) => found.push(Item::Const(c.index())),
                ExprKind::Construct { ty, .. } | ExprKind::Variant { ty, .. } => found.push(Item::Type(*ty)),
                _ => {}
            }
        });
        found.into_iter().for_each(|i| self.push(i));
        types.iter().for_each(|t| self.lty(t));
    }

    fn default(&mut self, d: &Expr) {
        if !self.g.is_apart(d) {
            self.by = Some(std::ptr::from_ref(d));
            self.expr(d);
            self.by = None;
        }
    }

    fn params(&mut self, ps: &[Param]) {
        for p in ps {
            self.dty(&p.check);
            self.lty(&p.ty);
        }
        ps[self.g.first_cpp_default(ps)..].iter().filter_map(|p| p.default.as_ref()).for_each(|d| self.default(d));
    }

    fn of(g: &Gen<'_>, item: Item) -> Vec<Need> {
        let lir = g.lir;
        let mut n = Needs { g, items: Vec::new(), hard: true, by: None };
        match item {
            Item::Type(t) => {
                let d = lir.ty(t);
                let of: Vec<(Option<u32>, u32, &Field)> = match &d.def {
                    _ if d.view_of.is_some() => {
                        n.hard = false;
                        n.push(Item::Type(lir.values_of(t)));
                        Vec::new()
                    }
                    TypeDef::Alias { of } => {
                        n.hard = false;
                        n.dty(of);
                        Vec::new()
                    }
                    TypeDef::Record { fields } => (0..).zip(fields).map(|(i, f)| (None, i, f)).collect(),
                    TypeDef::Sum { variants } => (0..)
                        .zip(variants)
                        .flat_map(|(tag, v)| (0..).zip(&v.fields).map(move |(i, f)| (Some(tag), i, f)))
                        .collect(),
                    TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
                };
                for (tag, i, f) in of {
                    n.hard = !g.is_boxed(t, tag, i);
                    n.dty(&f.check);
                    n.hard = true;
                    // `{}` needs no more than the field's type.
                    g.default_in_struct(f).iter().filter(|d| !is_empty(d)).for_each(|d| n.default(d));
                }
            }
            Item::Const(i) => {
                let d = &lir.consts[i];
                n.lty(&d.ty);
                d.declared.iter().for_each(|t| n.dty(t));
                if g.const_is_plain(ConstId(i as u32)) {
                    n.expr(&d.value);
                }
            }
            Item::Fn(i) => {
                let d = &lir.fns[i];
                n.params(&d.params);
                n.lty(&d.result);
                d.result_check.iter().for_each(|t| n.dty(t));
            }
            Item::Rule(i) => {
                let d = &lir.rules[i];
                n.params(&d.params);
                n.lty(&d.result);
                d.result_check.iter().for_each(|t| n.dty(t));
            }
        }
        n.items
    }
}

/// Whether the value prints as `{}`.
fn is_empty(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::None => true,
        ExprKind::List(xs) | ExprKind::SetOf(xs) => xs.is_empty(),
        ExprKind::MapOf(pairs) => pairs.is_empty(),
        _ => false,
    }
}

/// What the header text of a declaration names.
fn reach(g: &Gen<'_>, item: Item, head: &mut Reach) {
    let lir = g.lir;
    let mut call = |params: &[Param], result: &LTy, check: &Option<DTy>| {
        head.params(lir, params);
        head.lty(lir, result);
        check.iter().for_each(|x| head.dty(lir, x));
        let held = params[g.first_cpp_default(params)..].iter().filter_map(|p| p.default.as_ref());
        held.filter(|d| !g.is_apart(d)).for_each(|d| head.expr(lir, d));
    };
    match item {
        // It stands with the type whose values it has.
        Item::Type(t) if lir.ty(t).view_of.is_some() => {}
        Item::Type(t) => {
            if let TypeDef::Alias { of } = &lir.ty(t).def {
                head.dty(lir, of);
            }
            for f in fields(&lir.ty(t).def) {
                head.dty(lir, &f.check);
                f.default.iter().filter(|d| !g.is_apart(d)).for_each(|d| head.expr(lir, d));
            }
        }
        Item::Const(i) => {
            let d = &lir.consts[i];
            head.lty(lir, &d.ty);
            d.declared.iter().for_each(|t| head.dty(lir, t));
            if g.const_is_plain(ConstId(i as u32)) {
                head.expr(lir, &d.value);
            }
        }
        Item::Fn(i) => {
            let d = &lir.fns[i];
            call(&d.params, &d.result, &d.result_check);
            head.machine |= g.fn_ctx(FnId(i as u32));
        }
        Item::Rule(i) => {
            let d = &lir.rules[i];
            call(&d.params, &d.result, &d.result_check);
            head.machine = true;
        }
    }
}

/// The headers, and the defaults that keep one of them from an order.
fn headers(g: &Gen<'_>, knots: &mut Vec<*const Expr>) -> Headers {
    let count = g.lir.modules.len();
    let own: Vec<Vec<Item>> =
        g.lir.modules.iter().map(|m| Item::all(&ModuleDecls::of(g, m.id)).collect::<Vec<_>>()).collect();
    let reached = |items: &[Item]| {
        let mut all = Reach::default();
        items.iter().for_each(|i| reach(g, *i, &mut all));
        all
    };
    let includes: Vec<BTreeSet<ModuleId>> = own.iter().map(|items| reached(items).modules).collect();
    // What the header of each module includes, through any number of others.
    let behind: Vec<BTreeSet<ModuleId>> = (0..count)
        .map(|m| {
            let mut all = BTreeSet::new();
            let mut next: Vec<ModuleId> = includes[m].iter().copied().collect();
            while let Some(o) = next.pop() {
                if all.insert(o) {
                    next.extend(&includes[o.index()]);
                }
            }
            all
        })
        .collect();
    let id = |m: usize| g.lir.modules[m].id;
    let one = |a: usize, b: usize| a == b || behind[a].contains(&id(b)) && behind[b].contains(&id(a));
    let last = |m: usize| (0..count).rev().find(|o| one(m, *o)).unwrap_or(m);
    let home: Vec<usize> = (0..count).map(last).collect();
    let of = (0..count).map(|m| {
        let items: Vec<Item> = (0..count).filter(|o| home[*o] == m).flat_map(|o| own[o].iter().copied()).collect();
        let mut order = Order { g, mine: &items, done: Vec::new(), early: Vec::new(), open: Vec::new(), knots };
        items.iter().for_each(|i| order.visit(*i, true));
        let (items, early) = (order.done, order.early);
        Header { reach: reached(&items), items, early }
    });
    let of = of.collect();
    Headers { home: home.into_iter().map(id).collect(), of }
}

/// Puts the declarations of one header in order.
struct Order<'o, 'g, 'a> {
    g: &'g Gen<'a>,
    mine: &'o [Item],
    done: Vec<Item>,
    early: Vec<TypeId>,
    /// Those that wait for what they need, each with the default through which it needs the next.
    open: Vec<(Item, Option<*const Expr>)>,
    knots: &'o mut Vec<*const Expr>,
}

impl Order<'_, '_, '_> {
    fn visit(&mut self, item: Item, hard: bool) {
        if self.done.contains(&item) || !self.mine.contains(&item) {
            return;
        }
        // Named before it is defined, where C++ only needs it declared.
        if let (false, Item::Type(t)) = (hard, item)
            && self.g.lir.ty(t).recursive
            && self.g.lir.ty(t).view_of.is_none()
        {
            if !self.early.contains(&t) {
                self.early.push(t);
            }
            return;
        }
        if let Some(from) = self.open.iter().position(|(o, _)| *o == item) {
            match self.open[from..].iter().find_map(|(_, by)| *by) {
                Some(default) => self.knots.push(default),
                None => self.refuse(item),
            }
            return;
        }
        self.open.push((item, None));
        for need in Needs::of(self.g, item) {
            if let Some((_, by)) = self.open.last_mut() {
                *by = need.by;
            }
            self.visit(need.item, need.hard);
        }
        self.open.pop();
        self.done.push(item);
    }

    fn refuse(&self, item: Item) {
        let lir = self.g.lir;
        let span = match item {
            Item::Type(t) => lir.ty(t).info.span,
            Item::Const(i) => lir.consts[i].info.span,
            Item::Fn(i) => lir.fns[i].info.span,
            Item::Rule(i) => lir.rules[i].info.span,
        };
        self.g.unsupported(span, "a declaration whose C++ header needs itself declared first");
    }
}

/// The declarations of a header, each in the namespace of its module.
#[derive(Debug, Default)]
pub struct Spaces {
    text: String,
    open: String,
}

impl Spaces {
    pub fn add(&mut self, namespace: &str, text: &str) {
        if self.open != namespace {
            self.close();
            let _ = write!(self.text, "\nnamespace {namespace} {{\n\n");
            self.open = namespace.to_string();
        }
        self.text.push_str(text);
    }

    fn close(&mut self) {
        if !self.open.is_empty() {
            let _ = writeln!(self.text, "}}  // namespace {}", self.open);
        }
    }

    pub fn end(mut self) -> String {
        self.close();
        self.text
    }
}
