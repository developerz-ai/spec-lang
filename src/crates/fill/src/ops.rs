//! What a body can be made of: the operations of the language over the types that the hole and its locals bring, each as
//! text. Whether one is right where it stands nobody says here: the type checker sees them all ([`crate::bench`]).

use crate::form::{Form, Level};
use crate::hole::Hole;
use crate::literals::{Literal, literals};
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::*;
use spec_lang_types::{Checked, Member, Type, TypeArg, arguments, erase, head, members_of};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// A type by its place in [`Ops::types`].
pub(crate) type TypeNo = u16;

/// What a name counts that only examples use, and a number or a text that only they have: a body made of it does for
/// the examples and for nothing else.
pub(crate) const SPECIAL: u16 = 3;

/// More types than this are not looked at, those furthest from the hole left out.
const TYPES: usize = 48;

/// How an operation comes by its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The value of a local.
    Local(Name),
    /// Always the same: a literal, or a variant without fields.
    Fixed,
    /// It reads what is no term: a constant, a state, the clock, or what a `fn` reads.
    Reads,
    /// Nothing but what its terms are decides it.
    Pure,
    And,
    Or,
    /// The first term, or the second where the first fails or is `none`.
    Else,
    /// It asks a function of each item: of an `item`, giving a `gives`.
    Each {
        item: TypeNo,
        gives: TypeNo,
    },
}

/// An operation of two values of one type that gives a third, and that another one takes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Math {
    Plus,
    Minus,
    Times,
}

#[derive(Clone, Debug)]
pub(crate) struct Op {
    pub(crate) form: Form,
    /// How it is written with its terms the other way round, where that reads better: `x > 3` for `3 < x`.
    pub(crate) turned: Option<Form>,
    pub(crate) takes: Vec<TypeNo>,
    pub(crate) gives: TypeNo,
    pub(crate) weight: u16,
    pub(crate) kind: Kind,
    /// Its two terms can change places.
    pub(crate) commutes: bool,
    /// The place of a term that has to be a name or a literal, in a pattern.
    pub(crate) leaf: Option<u8>,
    /// The first term is one that can fail.
    pub(crate) of_failing: bool,
    /// It can fail.
    pub(crate) fails: bool,
    /// It makes a value of its parts and nothing else: `Vec3(a, y: b, z: c)`, `Some(a)`.
    pub(crate) makes: bool,
    pub(crate) math: Option<Math>,
}

impl Op {
    fn new(form: Form, takes: Vec<TypeNo>, gives: TypeNo, kind: Kind) -> Op {
        let (turned, commutes, leaf) = (None, false, None);
        let (of_failing, fails, makes, math) = (false, false, false, None);
        Op { form, turned, takes, gives, weight: 1, kind, commutes, leaf, of_failing, fails, makes, math }
    }

    /// `a + b + c`: what it gives may stand in both its places, and in any order.
    pub(crate) fn is_chain(&self) -> bool {
        self.commutes && self.takes.first() == Some(&self.gives) && self.takes.len() == 2
    }

    fn weighs(self, weight: u16) -> Op {
        Op { weight, ..self }
    }

    fn failing(self) -> Op {
        Op { fails: true, ..self }
    }
}

/// The operations over some types.
#[derive(Clone, Debug)]
pub(crate) struct Ops {
    pub(crate) types: Vec<Type>,
    /// Each as source writes it.
    pub(crate) words: Vec<String>,
    pub(crate) all: Vec<Op>,
    pub(crate) goal: TypeNo,
}

impl Ops {
    pub(crate) fn number(&self, t: &Type) -> Option<TypeNo> {
        self.types.iter().position(|x| x == t).and_then(|i| TypeNo::try_from(i).ok())
    }

    /// Everything for `hole`; `None` when nobody could write its type there.
    pub(crate) fn of(program: &Checked, hole: &Hole) -> Option<Ops> {
        let mut make = Make::new(program, hole);
        let goal = make.seed(&hole.ty)?;
        let locals: Vec<(Name, Option<TypeNo>)> = hole.locals.iter().map(|(n, t)| (*n, make.seed(t))).collect();
        for (name, ty) in locals {
            let form = Form::word(name.as_str(), Level::Atom);
            make.all.extend(ty.map(|ty| Op::new(form, Vec::new(), ty, Kind::Local(name))));
        }
        make.seed(&Type::Bool)?;
        make.places();
        let mut next = 0;
        while next < make.types.len() {
            make.of_type(next);
            next += 1;
        }
        make.fns();
        make.logic();
        make.literals();
        make.options();
        let Make { types, words, all, .. } = make;
        let mut ops = Ops { types, words, all, goal };
        ops.keep_what_leads_to_the_goal();
        Some(ops)
    }

    /// Leaves out what makes no part of a body: a `Bool` is one, for `if` asks it.
    fn keep_what_leads_to_the_goal(&mut self) {
        let mut wanted: BTreeSet<TypeNo> = [Some(self.goal), self.number(&Type::Bool)].into_iter().flatten().collect();
        loop {
            let before = wanted.len();
            for op in &self.all {
                if wanted.contains(&op.gives) {
                    wanted.extend(&op.takes);
                    if let Kind::Each { gives, .. } = op.kind {
                        wanted.insert(gives);
                    }
                }
            }
            if wanted.len() == before {
                break;
            }
        }
        self.all.retain(|op| wanted.contains(&op.gives));
    }
}

struct Make<'a> {
    program: &'a Checked,
    p: &'a Program,
    hole: &'a Hole,
    home: ModuleId,
    types: Vec<Type>,
    words: Vec<String>,
    /// The words of the types that the hole and its locals bring: a number of another kind is made of none of them.
    seeds: BTreeSet<&'static str>,
    refs: BTreeMap<DeclRef, BTreeSet<DeclRef>>,
    all: Vec<Op>,
}

impl<'a> Make<'a> {
    fn new(program: &'a Checked, hole: &'a Hole) -> Self {
        let p = &program.prog;
        let (types, words, seeds, all) = (Vec::new(), Vec::new(), BTreeSet::new(), Vec::new());
        Make { program, p, hole, home: p.info(hole.decl).module, types, words, seeds, refs: decl_refs(p), all }
    }

    /// The type of the hole or of a local.
    fn seed(&mut self, t: &Type) -> Option<TypeNo> {
        self.seeds.extend(rare(t));
        if self.seeds.contains("money") {
            // What a product of an amount is before somebody rounds it.
            self.seeds.insert("decimal");
        }
        self.ty(t)
    }

    /// The number of a type; `None` for one that no declaration here could write, or that leads too far.
    fn ty(&mut self, t: &Type) -> Option<TypeNo> {
        if let Some(i) = self.types.iter().position(|x| x == t) {
            return TypeNo::try_from(i).ok();
        }
        if self.types.len() >= TYPES || depth(t) > 4 || rare(t).iter().any(|word| !self.seeds.contains(word)) {
            return None;
        }
        let word = self.word(t)?;
        self.types.push(t.clone());
        self.words.push(word);
        TypeNo::try_from(self.types.len() - 1).ok()
    }

    /// `t` as this module writes it.
    fn word(&self, t: &Type) -> Option<String> {
        if t.any(&|t| matches!(t, Type::Func(..) | Type::RangeOf(_) | Type::Param(_) | Type::Never | Type::Error)) {
            return None;
        }
        let written = t.written()?;
        let unseen = Cell::new(false);
        let name = |d: DeclRef| {
            self.p.name_in(self.home, d).unwrap_or_else(|| {
                unseen.set(true);
                String::new()
            })
        };
        let text = TyText { p: self.p, name: &name, claim: &str::to_string }.ty(&written);
        (!unseen.get()).then_some(text)
    }

    fn add(&mut self, op: Op) {
        self.all.push(op);
    }

    /// The states and constants that have a name here, and the clock.
    fn places(&mut self) {
        let of_fns = |d: &DeclRef| !matches!(d, DeclRef::Test(_) | DeclRef::Law(_) | DeclRef::App(_));
        let used: BTreeSet<DeclRef> =
            self.refs.iter().filter(|(from, _)| of_fns(from)).flat_map(|(_, to)| to.iter().copied()).collect();
        let is_rule = matches!(self.hole.decl, DeclRef::Rule(_));
        for d in self.p.own() {
            let (ty, weight) = match d {
                DeclRef::State(s) => (erase(self.p, &self.p.state(s).ty, &[]), if is_rule { 1 } else { 2 }),
                DeclRef::Const(c) => {
                    let c = self.p.constant(c);
                    let ty = match &c.ty {
                        Some(ty) => erase(self.p, ty, &[]),
                        None => self.program.typed.ty(&c.value).cloned().unwrap_or(Type::Error),
                    };
                    (ty, if used.contains(&d) { 1 } else { SPECIAL })
                }
                _ => continue,
            };
            // The states of others are read through what they offer.
            let is_near = self.p.info(d).module == self.home || matches!(d, DeclRef::Const(_));
            let Some(name) = self.p.name_in(self.home, d).filter(|_| is_near && !self.p.is_part(d)) else { continue };
            if let Some(ty) = self.ty(&ty) {
                self.add(Op::new(Form::word(name, Level::Post), Vec::new(), ty, Kind::Reads).weighs(weight));
            }
        }
        if self.asks_the_clock()
            && let Some(ty) = self.ty(&Type::Time)
        {
            self.add(Op::new(Form::word("now()", Level::Post), Vec::new(), ty, Kind::Reads));
        }
    }

    /// Whether what holds the hole says that it reads the clock, or is a rule beside something that does.
    fn asks_the_clock(&self) -> bool {
        let clock = |uses: &[String]| uses.iter().any(|u| u == "clock.read");
        match self.hole.decl {
            DeclRef::Fn(f) => clock(&self.p.func(f).uses),
            DeclRef::Rule(r) if !self.p.rule(r).uses.is_empty() => clock(&self.p.rule(r).uses),
            _ => {
                let file = self.p.info(self.hole.decl).span.file;
                self.p.sources.get(file).is_some_and(|f| f.text.contains("now()") || f.text.contains("clock."))
            }
        }
    }

    /// What there is to do with a value of type `i`.
    fn of_type(&mut self, i: usize) {
        let (Some(t), Ok(i)) = (self.types.get(i).cloned(), TypeNo::try_from(i)) else { return };
        self.arithmetic(&t, i);
        self.comparisons(&t, i);
        self.members(&t, i);
        match &t {
            Type::Named(id, own) => self.declared(*id, own, i),
            Type::Option(of) => {
                let none = Form::word("none", Level::Atom);
                self.add(Op::new(none, Vec::new(), i, Kind::Fixed));
                if let Some(of) = self.ty(of) {
                    self.add(Op { makes: true, ..Op::new(Form::call("Some", &["value"]), vec![of], i, Kind::Pure) });
                }
            }
            Type::List(of) => {
                self.add(Op::new(Form::word("[]", Level::Atom), Vec::new(), i, Kind::Fixed));
                if let Some(of) = self.ty(of) {
                    let one = Form::of("[{0}]", &[], Level::Atom);
                    self.add(Op::new(one, vec![of], i, Kind::Pure));
                    self.index(i, &Type::int(), of);
                }
            }
            Type::Set(of) => {
                self.add(Op::new(Form::word("Set()", Level::Post), Vec::new(), i, Kind::Fixed));
                if let Some(of) = self.ty(of) {
                    self.is_in(of, i);
                }
            }
            Type::Map(key, value) => {
                self.add(Op::new(Form::word("Map()", Level::Post), Vec::new(), i, Kind::Fixed));
                if let Some(value) = self.ty(value) {
                    self.index(i, key, value);
                }
                if let Some(key) = self.ty(key) {
                    self.is_in(key, i);
                }
            }
            Type::Tuple(parts) if (2..=3).contains(&parts.len()) => {
                let takes: Option<Vec<TypeNo>> = parts.iter().map(|t| self.ty(t)).collect();
                let places: Vec<String> = (0..parts.len()).map(|n| format!("{{{n}}}")).collect();
                let form = Form::of(&format!("({})", places.join(", ")), &[], Level::Atom);
                if let Some(takes) = takes {
                    self.add(Op::new(form, takes, i, Kind::Pure));
                }
            }
            Type::Unit => self.add(Op::new(Form::word("()", Level::Atom), Vec::new(), i, Kind::Fixed)),
            _ => {}
        }
    }

    fn index(&mut self, of: TypeNo, key: &Type, value: TypeNo) {
        if let Some(key) = self.ty(key) {
            let form = Form::of("{0}[{1}]", &[Level::Post, Level::Any], Level::Post);
            self.add(Op::new(form, vec![of, key], value, Kind::Pure).failing());
        }
    }

    fn is_in(&mut self, item: TypeNo, of: TypeNo) {
        if let Some(bool) = self.ty(&Type::Bool) {
            self.add(Op::new(
                Form::infix("in", Level::Bar, Level::Bar).at(Level::Compare),
                vec![item, of],
                bool,
                Kind::Pure,
            ));
        }
    }

    fn arithmetic(&mut self, t: &Type, i: TypeNo) {
        let plus = || Form::infix("+", Level::Sum, Level::Product);
        let minus = || Form::infix("-", Level::Sum, Level::Product);
        let turned = |form, levels: &[Level]| Some(Form::of(form, levels, levels[1]));
        let times = || Form::infix("*", Level::Product, Level::Unary);
        let pure = |form, takes| Op::new(form, takes, i, Kind::Pure);
        let int = self.ty(&Type::int());
        match t {
            Type::Int(_) | Type::Decimal(..) | Type::Float(_) | Type::Time => {
                let turned = turned("{1} + {0}", &[Level::Product, Level::Sum]);
                self.add(Op { commutes: true, turned, math: Some(Math::Plus), ..pure(plus(), vec![i, i]) });
                self.add(Op { math: Some(Math::Minus), ..pure(minus(), vec![i, i]) });
                self.add(pure(Form::of("-{0}", &[Level::Unary], Level::Unary), vec![i]));
            }
            Type::Date => {
                let Some(int) = int else { return };
                self.add(pure(plus(), vec![i, int]));
                self.add(pure(minus(), vec![i, int]));
                self.add(Op::new(minus(), vec![i, i], int, Kind::Pure));
            }
            _ => return,
        }
        let has_no_unit = matches!(t, Type::Int(u) | Type::Decimal(_, u) | Type::Float(u) if u.is_none());
        if has_no_unit {
            let turned = turned("{1} * {0}", &[Level::Unary, Level::Product]);
            self.add(Op { commutes: true, turned, math: Some(Math::Times), ..pure(times(), vec![i, i]) });
        } else if let (Some(int), false) = (int, *t == Type::Date) {
            self.add(pure(times(), vec![i, int]));
        }
        if *t == Type::int() {
            self.add(pure(Form::infix("mod", Level::Product, Level::Unary), vec![i, i]).failing());
        }
        // What a product or a quotient of a decimal is before somebody rounds it.
        if let Type::Decimal(scale, unit) = t
            && *scale != Scale::Exact
            && let (Some(exact), Some(number)) = (
                self.ty(&Type::Decimal(Scale::Exact, unit.clone())),
                self.ty(&Type::Decimal(Scale::Exact, num::Dim::NONE)),
            )
        {
            self.add(Op::new(times(), vec![i, number], exact, Kind::Pure));
            for (mode, weight) in [("half_even", 1), ("floor", 2), ("ceil", 2), ("half_away", 2)] {
                let form = Form::of(&format!("{{0}}.round({mode})"), &[Level::Post], Level::Post);
                self.add(Op::new(form, vec![exact], i, Kind::Pure).weighs(weight));
            }
            if let Some(int) = int {
                let over = Form::infix("/", Level::Product, Level::Unary);
                self.add(Op::new(over, vec![i, int], exact, Kind::Pure).failing());
            }
        }
    }

    fn comparisons(&mut self, t: &Type, i: TypeNo) {
        let Some(bool) = self.ty(&Type::Bool) else { return };
        let compare = |op: &str| Form::infix(op, Level::Bar, Level::Bar).at(Level::Compare);
        let turned = |op: &str| Form::of(&format!("{{1}} {op} {{0}}"), &[Level::Bar, Level::Bar], Level::Compare);
        if matches!(t, Type::Int(_) | Type::Word(_) | Type::Decimal(..) | Type::Float(_) | Type::Time | Type::Date) {
            for (op, other) in [("<", ">"), ("<=", ">=")] {
                let op = Op::new(compare(op), vec![i, i], bool, Kind::Pure);
                self.add(Op { turned: Some(turned(other)), ..op });
            }
        }
        // Of two collections, or of two `Bool`s, hardly anybody asks it.
        let is_one = !matches!(t, Type::Bool | Type::Unit | Type::List(_) | Type::Set(_) | Type::Map(..));
        if is_one && !t.holds_function() {
            for op in ["==", "!="] {
                let same = Op::new(compare(op), vec![i, i], bool, Kind::Pure);
                self.add(Op { commutes: true, turned: Some(turned(op)), ..same });
            }
        }
    }

    fn logic(&mut self) {
        let Some(bool) = self.ty(&Type::Bool) else { return };
        let two = |op: &str, [level, tighter]: [Level; 2], kind| {
            let turned = Some(Form::of(&format!("{{1}} {op} {{0}}"), &[tighter, level], level));
            Op { commutes: true, turned, ..Op::new(Form::infix(op, level, tighter), vec![bool, bool], bool, kind) }
        };
        self.add(two("and", [Level::And, Level::Not], Kind::And));
        self.add(two("or", [Level::Or, Level::And], Kind::Or));
        self.add(Op::new(Form::of("not {0}", &[Level::Not], Level::Not), vec![bool], bool, Kind::Pure));
        for word in ["true", "false"] {
            self.add(Op::new(Form::word(word, Level::Atom), Vec::new(), bool, Kind::Fixed));
        }
    }

    /// What stands behind a dot: the members of core and the fields and members that a declared type has.
    fn members(&mut self, t: &Type, i: TypeNo) {
        if let Some(of) = head(t).filter(|h| !matches!(h, CoreHead::Word | CoreHead::Atomic | CoreHead::Array)) {
            let sigs: Vec<(&str, &CoreSig)> = self.p.core.members.of(of).collect();
            sigs.into_iter().for_each(|(name, sig)| self.core_member(t, i, name, sig));
        }
        let Type::Named(_, own) = t else { return };
        for m in members_of(self.p, t) {
            match m.member {
                Member::Field { ty, index } => {
                    let TypeDef::Record(fields) = &self.p.ty(ty).def else { continue };
                    self.field(i, &m.name, fields.get(index as usize), own, false);
                }
                Member::VariantField { ty, by_tag } => {
                    let TypeDef::Sum(variants) = &self.p.ty(ty).def else { continue };
                    let some = variants.iter().zip(&by_tag).find_map(|(v, at)| v.fields.get((*at)? as usize));
                    self.field(i, &m.name, some, own, by_tag.iter().any(Option::is_none));
                }
                Member::Decl(DeclRef::Fn(f)) => self.calls(f, Some((i, &m.name))),
                _ => {}
            }
        }
    }

    fn field(&mut self, of: TypeNo, name: &str, field: Option<&Field>, own: &[TypeArg], fails: bool) {
        let Some(ty) = field.and_then(|f| self.ty(&erase(self.p, &f.ty, own))) else { return };
        let form = Form::of(&format!("{{0}}.{name}"), &[Level::Post], Level::Post);
        self.add(Op { fails, ..Op::new(form, vec![of], ty, Kind::Pure) });
    }

    fn core_member(&mut self, t: &Type, i: TypeNo, name: &str, sig: &CoreSig) {
        let own = arguments(t);
        let is_for_it = sig.receiver.as_ref().is_none_or(|only| erase(self.p, only, &own) == *t);
        if sig.on_type || sig.kind == OpKind::Rule || !is_for_it {
            return;
        }
        let fails = !sig.fails.is_empty();
        let result = |own: &[TypeArg]| erase(self.p, &sig.result, own);
        let Some(params) = &sig.params else {
            if let Some(gives) = self.ty(&result(&own)) {
                let form = Form::of(&format!("{{0}}.{name}"), &[Level::Post], Level::Post);
                self.add(Op { fails, ..Op::new(form, vec![i], gives, Kind::Pure) });
            }
            return;
        };
        if let Some(at) = params.iter().position(|x| matches!(x.ty, Ty::Func(..))) {
            if at == 0 {
                self.asks_each(t, i, name, sig, &params[0]);
            }
            // `xs.sum()`, `xs.sort()`: of the items themselves.
            let inner = t.inside().first().map(|t| (*t).clone());
            let (Some(item), true) = (inner, params.iter().all(|x| x.default.is_some())) else { return };
            if is_number(&item) || name != "sum" && is_ordered(&item) {
                let mut own = own.clone();
                own.extend(sig.generics.iter().map(|_| TypeArg::Ty(item.clone())));
                if let Some(gives) = self.ty(&result(&own)) {
                    let form = Form::member(name, &[]);
                    self.add(Op { fails, ..Op::new(form, vec![i], gives, Kind::Pure) });
                }
            }
            return;
        }
        if !sig.generics.is_empty() {
            return;
        }
        let Some(gives) = self.ty(&result(&own)) else { return };
        let rounds = erase(self.p, &Ty::Named(self.p.core.ids.rounding, Vec::new()), &[]);
        let mut takes = vec![i];
        let mut modes = "";
        for x in params.iter().filter(|x| x.default.is_none()) {
            let ty = erase(self.p, &x.ty, &own);
            if ty == rounds {
                modes = "floor ceil half_even half_away";
                continue;
            }
            let Some(ty) = self.ty(&ty) else { return };
            takes.push(ty);
        }
        let places: Vec<String> = (1..takes.len()).map(|n| format!("{{{n}}}")).collect();
        if modes.is_empty() {
            let form = Form::of(&format!("{{0}}.{name}({})", places.join(", ")), &[Level::Post], Level::Post);
            self.add(Op { fails, ..Op::new(form, takes, gives, Kind::Pure) });
            return;
        }
        // `x.round(half_even)` of a decimal is an operation of its own: `Self` is what is rounded, not what comes out.
        if matches!(t, Type::Decimal(..)) && name == "round" {
            return;
        }
        for mode in modes.split(' ') {
            let args = places.iter().cloned().chain([mode.to_string()]).collect::<Vec<_>>().join(", ");
            let form = Form::of(&format!("{{0}}.{name}({args})"), &[Level::Post], Level::Post);
            let op = Op::new(form, takes.clone(), gives, Kind::Pure).weighs(if mode == "floor" { 1 } else { 2 });
            self.add(Op { fails, ..op });
        }
    }

    /// `xs.filter(it > 3)`: a member that asks a function of each item.
    fn asks_each(&mut self, t: &Type, i: TypeNo, name: &str, sig: &CoreSig, f: &Param) {
        let own = arguments(t);
        let known: Vec<Type> = self.types.clone();
        // What the function may give: what the member says, else any type there is that will do.
        let given: Vec<Option<Type>> = match (sig.generics.first(), sig.generics.len()) {
            (None, _) => vec![None],
            (Some(g), 1) => {
                let will_do = |t: &&Type| match g.bound {
                    Bound::Number => is_number(t),
                    Bound::Key => is_ordered(t),
                    _ => !matches!(t, Type::Unit | Type::Bool),
                };
                known.iter().filter(will_do).cloned().map(Some).collect()
            }
            _ => return,
        };
        for given in given {
            let mut own = own.clone();
            own.extend(given.map(TypeArg::Ty));
            let Type::Func(items, gives) = erase(self.p, &f.ty, &own) else { return };
            let [item] = items.as_slice() else { return };
            let (Some(item), Some(gives), Some(result)) =
                (self.ty(item), self.ty(&gives), self.ty(&erase(self.p, &sig.result, &own)))
            else {
                continue;
            };
            let form = Form::of(&format!("{{0}}.{name}({{1}})"), &[Level::Post], Level::Post);
            let kind = Kind::Each { item, gives };
            self.add(Op { fails: !sig.fails.is_empty(), ..Op::new(form, vec![i], result, kind) });
        }
    }

    /// The constructors of a declared type, and what asks which variant a value is.
    fn declared(&mut self, id: TypeId, own: &[TypeArg], i: TypeNo) {
        let p = self.p;
        let Some(name) = p.name_in(self.home, DeclRef::Type(id)) else { return };
        let own: Vec<TypeArg> = own.to_vec();
        match &p.ty(id).def {
            TypeDef::Record(fields) => {
                self.constructor(&name, fields, &own, i);
                for f in fields {
                    if let Some(ty) = self.ty(&erase(p, &f.ty, &own)) {
                        let form = Form::of(&format!("{{0}}.with({}: {{1}})", f.name), &[Level::Post], Level::Post);
                        self.add(Op::new(form, vec![i, ty], i, Kind::Pure));
                    }
                }
            }
            TypeDef::Sum(variants) => {
                // `core.Free` for a type that is `core.Seat` here.
                let outer = name.rsplit_once('.').map_or(String::new(), |(outer, _)| format!("{outer}."));
                for v in variants {
                    let variant = format!("{outer}{}", v.name);
                    if v.fields.is_empty() {
                        self.add(Op::new(Form::word(variant, Level::Post), Vec::new(), i, Kind::Fixed));
                        continue;
                    }
                    self.constructor(&variant, &v.fields, &own, i);
                    self.asks_variant(&variant, &v.fields, &own, i);
                }
            }
            TypeDef::Alias(_) | TypeDef::Rules(_) => {}
        }
    }

    fn constructor(&mut self, name: &str, fields: &[Field], own: &[TypeArg], i: TypeNo) {
        // With all of its fields, and without those that have a default.
        let needed: Vec<&Field> = fields.iter().filter(|f| f.default.is_none()).collect();
        let mut ways = vec![needed];
        if ways[0].len() < fields.len() {
            ways.push(fields.iter().collect());
        }
        for fields in ways.into_iter().filter(|w| (1..=MOST_TERMS).contains(&w.len())) {
            let takes: Option<Vec<TypeNo>> = fields.iter().map(|f| self.ty(&erase(self.p, &f.ty, own))).collect();
            let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            if let Some(takes) = takes {
                self.add(Op { makes: true, ..Op::new(Form::call(name, &names), takes, i, Kind::Pure) });
            }
        }
    }

    /// `s.is(Held(_, _))`, and with a name that is there already in one of the places: `s.is(Held(by, _))`.
    fn asks_variant(&mut self, variant: &str, fields: &[Field], own: &[TypeArg], i: TypeNo) {
        let Some(bool) = self.ty(&Type::Bool) else { return };
        let of = |places: Vec<&str>| {
            Form::of(&format!("{{0}}.is({variant}({}))", places.join(", ")), &[Level::Post, Level::Atom], Level::Post)
        };
        self.add(Op::new(of(vec!["_"; fields.len()]), vec![i], bool, Kind::Pure));
        for (n, f) in fields.iter().enumerate() {
            if let Some(ty) = self.ty(&erase(self.p, &f.ty, own)) {
                let mut places = vec!["_"; fields.len()];
                places[n] = "{1}";
                self.add(Op { leaf: Some(1), ..Op::new(of(places), vec![i, ty], bool, Kind::Pure) });
            }
        }
    }

    /// The program's own functions that have a name here, but the one the hole is in and those that come to it.
    fn fns(&mut self) {
        let leaning = leaning_on(&self.refs, self.hole.decl);
        for d in self.p.own() {
            if let DeclRef::Fn(f) = d
                && !leaning.contains(&d)
                && !self.p.info(d).name.contains('.')
            {
                self.calls(f, None);
            }
        }
    }

    /// A call of `f`, or of a member called on a value of a type.
    fn calls(&mut self, f: FnId, on: Option<(TypeNo, &str)>) {
        let p = self.p;
        let d = p.func(f);
        let is_plain = d.generics.is_empty() && d.access.is_empty() && !d.result_own && d.body.foreign().is_none();
        if !is_plain || d.params.iter().any(|x| x.mode != Mode::Val) || d.params.len() > MOST_TERMS {
            return;
        }
        let needed: Vec<&Param> = d.params.iter().filter(|x| x.default.is_none()).collect();
        let takes: Option<Vec<TypeNo>> = needed.iter().map(|x| self.known(&erase(p, &x.ty, &[]))).collect();
        let result = d.result.as_ref().map(|t| erase(p, t, &[]));
        let result = result.or_else(|| self.program.typed.results.get(&DeclRef::Fn(f)).cloned());
        let (Some(takes), Some(gives)) = (takes, result.and_then(|t| self.ty(&t))) else { return };
        let names: Vec<&str> = needed.iter().map(|x| x.name.as_str()).collect();
        let form = match on {
            Some((of, name)) if takes.first() == Some(&of) => Form::member(name, &names[1..]),
            Some(_) => return,
            None => match p.name_in(self.home, DeclRef::Fn(f)) {
                Some(name) if takes.is_empty() => Form::word(format!("{name}()"), Level::Post),
                Some(name) => Form::call(&name, &names),
                None => return,
            },
        };
        let fails = self.program.typed.fails.get(&DeclRef::Fn(f)).is_some_and(|fails| !fails.is_empty());
        let kind = if self.reads_a_world(DeclRef::Fn(f)) { Kind::Reads } else { Kind::Pure };
        self.add(Op { fails, ..Op::new(form, takes, gives, kind) });
    }

    /// Whether what `d` gives can hang on more than its arguments.
    fn reads_a_world(&self, d: DeclRef) -> bool {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![d]);
        while let Some(d) = todo.pop() {
            let is_told = matches!(d, DeclRef::Fn(f) if f != self.p.core.ids.now);
            if !is_told && !matches!(d, DeclRef::Type(_) | DeclRef::Const(_)) {
                return true;
            }
            if seen.insert(d) {
                todo.extend(self.refs.get(&d).into_iter().flatten());
            }
        }
        false
    }

    /// The number of a type that is there already.
    fn known(&self, t: &Type) -> Option<TypeNo> {
        self.types.iter().position(|x| x == t).and_then(|i| TypeNo::try_from(i).ok())
    }

    fn literals(&mut self) {
        for Literal { text, ty, weight } in literals(self.program, self.hole) {
            if let Some(ty) = self.known(&ty) {
                let level = if text.starts_with('-') { Level::Unary } else { Level::Post };
                self.add(Op::new(Form::word(text, level), Vec::new(), ty, Kind::Fixed).weighs(weight));
            }
        }
    }

    /// `x else y`, for an `Option` and for what can fail; and `x else fail E`, for the errors that somebody expects.
    fn options(&mut self) {
        let errors = expected_failures(self.program, self.hole);
        for i in 0..self.types.len() {
            let Ok(ty) = TypeNo::try_from(i) else { return };
            let or_else = || Form::of("{0} else {1}", &[Level::Implies, Level::Post], Level::Any);
            let or_fail = |e: &String| Form::of(&format!("{{0}} else fail {e}"), &[Level::Implies], Level::Any);
            if let Type::Option(of) = &self.types[i]
                && let Some(of) = self.known(of)
            {
                self.add(Op::new(or_else(), vec![ty, of], of, Kind::Else));
                errors.iter().for_each(|e| self.all.push(Op::new(or_fail(e), vec![ty], of, Kind::Else).failing()));
            }
            self.add(Op { of_failing: true, ..Op::new(or_else(), vec![ty, ty], ty, Kind::Else) });
            for e in &errors {
                let op = Op::new(or_fail(e), vec![ty], ty, Kind::Else).failing();
                self.add(Op { of_failing: true, ..op });
            }
        }
    }
}

/// An operation has no more terms than this.
pub(crate) const MOST_TERMS: usize = 4;

/// Every declaration that reaches `target` through what it names, itself included.
fn leaning_on(refs: &BTreeMap<DeclRef, BTreeSet<DeclRef>>, target: DeclRef) -> BTreeSet<DeclRef> {
    let mut found = BTreeSet::from([target]);
    loop {
        let more = refs.iter().filter(|(from, to)| !found.contains(from) && to.iter().any(|d| found.contains(d)));
        let more: Vec<DeclRef> = more.map(|(from, _)| *from).collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// The names of the errors that the examples expect of the declaration with the hole, or that it says it may give. One
/// that holds data is not among them: nobody says which.
pub(crate) fn expected_failures(program: &Checked, hole: &Hole) -> Vec<String> {
    let p = &program.prog;
    let mut found = BTreeSet::new();
    let mut of = |f: &Failure| {
        let has_data =
            f.error.ty.is_some_and(|t| matches!(&p.ty(t).def, TypeDef::Record(fields) if !fields.is_empty()));
        if !has_data && f.args.is_empty() && f.error.name != "Missing" {
            found.insert(f.error.name.clone());
        }
    };
    if let DeclRef::Fn(f) = hole.decl {
        for case in &p.func(f).cases {
            if let Expect::Fail(f) = &case.expect {
                of(f);
            }
        }
        for error in &p.func(f).fails {
            of(&Failure { error: error.clone(), args: Args::default() });
        }
    }
    found.into_iter().collect()
}

fn is_number(t: &Type) -> bool {
    matches!(t, Type::Int(_) | Type::Decimal(..) | Type::Float(_) | Type::Time)
}

fn is_ordered(t: &Type) -> bool {
    is_number(t) || matches!(t, Type::Text | Type::Date | Type::Id(_))
}

fn depth(t: &Type) -> usize {
    1 + t.inside().into_iter().map(depth).max().unwrap_or(0)
}

/// The kinds of values in `t` that are looked at only where the hole or a local has them: they lead far away.
fn rare(t: &Type) -> Vec<&'static str> {
    let mut words = Vec::new();
    match t {
        Type::Word(_) => words.push("word"),
        Type::Bytes => words.push("bytes"),
        Type::Regex => words.push("regex"),
        Type::Url => words.push("url"),
        Type::Float(_) => words.push("float"),
        Type::Decimal(_, unit) => words.push(if unit.is_none() { "decimal" } else { "money" }),
        Type::Data => words.push("data"),
        Type::Token => words.push("token"),
        Type::Tuple(_) | Type::Group(_) => words.push("tuple"),
        Type::Array(..) | Type::Atomic(_) => words.push("machine"),
        _ => {}
    }
    words.extend(t.inside().into_iter().flat_map(rare));
    words
}
