//! The values a draw may take again because they are there already: in the world, and in the call that led to it. One under
//! a label is there only for a place that is under it too: elsewhere a report would show what the label hides.

use crate::numbers::{Nanos, Number, Numbers, is_number};
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::*;
use spec_lang_types::Checked;
use std::cell::RefCell;
use std::rc::Rc;

/// The labels of every place that a draw fills or reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Marks<'p> {
    program: &'p Checked,
    /// Whether there are any, which most programs do not have.
    any: bool,
}

impl<'p> Marks<'p> {
    pub(crate) fn new(program: &'p Checked) -> Self {
        Marks { program, any: program.prog.has_labels() }
    }

    /// Every set of labels that a place may have here.
    pub(crate) fn sets(self) -> &'static [LabelSet] {
        if self.any { &LabelSet::ALL } else { &LabelSet::ALL[..1] }
    }

    pub(crate) fn param(self, x: &Param) -> LabelSet {
        self.known(&x.labels, &x.ty, x.span)
    }

    pub(crate) fn state(self, s: &StateDecl) -> LabelSet {
        self.known(&s.info.labels, &s.ty, s.info.name_span)
    }

    pub(crate) fn constant(self, c: &ConstDecl) -> LabelSet {
        c.ty.as_ref().map_or(LabelSet::NONE, |ty| self.known(&c.info.labels, ty, c.info.name_span))
    }

    pub(crate) fn field(self, f: &Field) -> LabelSet {
        if self.any { self.program.prog.labels_of(&f.labels, &f.ty) } else { LabelSet::NONE }
    }

    /// Those written there, and those that the program gives to what is declared at `at`.
    fn known(self, on: &[Label], ty: &Ty, at: spec_lang_syntax::Span) -> LabelSet {
        if !self.any {
            return LabelSet::NONE;
        }
        self.program.prog.labels_of(on, ty).join(self.program.labels.at(at))
    }
}

/// What a draw sees that fills a place under the labels `under`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sight<'p> {
    pub(crate) marks: Marks<'p>,
    pub(crate) under: LabelSet,
}

/// What a draw looks for in what is around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Sought {
    At(Ty),
    Numbers,
    Texts,
}

/// Where a value of what is sought can stand: nobody looks into anything else.
#[derive(Debug)]
pub(crate) struct Holders {
    sought: Sought,
    /// By the number of a declared type, whether it can hold one.
    named: Vec<bool>,
}

impl Holders {
    pub(crate) fn of(p: &Program, sought: Sought) -> Self {
        let mut found = Holders { sought, named: vec![false; p.types.len()] };
        let mut grows = true;
        while grows {
            grows = false;
            for (i, t) in p.types.iter().enumerate() {
                if !found.named[i] && found.finds(&t.def) {
                    (found.named[i], grows) = (true, true);
                }
            }
        }
        found
    }

    fn finds(&self, def: &TypeDef) -> bool {
        match def {
            TypeDef::Alias(t) => self.may(t),
            TypeDef::Record(fields) => fields.iter().any(|f| self.may(&f.ty)),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).any(|f| self.may(&f.ty)),
            TypeDef::Rules(_) => false,
        }
    }

    /// Whether a value that stands at `ty` is one.
    fn is(&self, ty: &Ty) -> bool {
        match &self.sought {
            Sought::At(sought) => ty == sought,
            Sought::Numbers => is_number(ty),
            Sought::Texts => *ty == Ty::Text,
        }
    }

    /// Whether one may stand at `ty`, or inside of it. What an argument of a type leads to is not worked out: one may.
    fn may(&self, ty: &Ty) -> bool {
        self.is(ty)
            || match ty {
                Ty::Named(t, args) => !args.is_empty() || self.named.get(t.index()) != Some(&false),
                Ty::Param(_) => true,
                Ty::Where(t, _) | Ty::Len(t, ..) | Ty::Atomic(t) | Ty::Replicated(t, _) => self.may(t),
                Ty::Option(t) | Ty::List(t) | Ty::Set(t) | Ty::Array(t, _) => self.may(t),
                Ty::Map(k, t) => self.may(k) || self.may(t),
                Ty::Tuple(ts) => ts.iter().any(|t| self.may(t)),
                // [`Sight::inside`] goes into no other.
                _ => false,
            }
    }
}

/// The values that a draw under these labels finds at a type.
type Asked = (LabelSet, Ty, Rc<Vec<Value>>);

/// What the check that runs mentions, its constants as values with their types.
#[derive(Debug, Default)]
pub(crate) struct Known {
    pub(crate) mentions: Mentions,
    /// The numbers among them.
    pub(crate) numbers: Numbers,
    consts: Vec<(ConstId, Value)>,
    /// What was asked for once.
    asked: RefCell<Vec<Asked>>,
    holders: RefCell<Vec<Rc<Holders>>>,
}

impl Known {
    pub(crate) fn new(mentions: Mentions, consts: Vec<(ConstId, Value)>) -> Self {
        Known {
            numbers: Numbers::mentioned(&mentions),
            mentions,
            consts,
            asked: RefCell::default(),
            holders: RefCell::default(),
        }
    }

    /// Where values of what is sought can stand.
    pub(crate) fn holders(
        &self,
        p: &Program,
        is_sought: impl Fn(&Sought) -> bool,
        sought: impl FnOnce() -> Sought,
    ) -> Rc<Holders> {
        if let Some(known) = self.holders.borrow().iter().find(|h| is_sought(&h.sought)) {
            return known.clone();
        }
        let now = Rc::new(Holders::of(p, sought()));
        self.holders.borrow_mut().push(now.clone());
        now
    }

    /// Those of `ty` itself.
    pub(crate) fn holders_of(&self, p: &Program, ty: &Ty) -> Rc<Holders> {
        self.holders(p, |s| matches!(s, Sought::At(t) if t == ty), || Sought::At(ty.clone()))
    }

    /// The values of the constants that stand at exactly the type `ty`.
    pub(crate) fn of(&self, sight: Sight<'_>, ty: &Ty) -> Rc<Vec<Value>> {
        if let Some((.., values)) = self.asked.borrow().iter().find(|(by, t, _)| *by == sight.under && t == ty) {
            return values.clone();
        }
        let p = &sight.marks.program.prog;
        let mut out = Vec::new();
        let into = self.holders_of(p, ty);
        for (c, v) in &self.consts {
            let c = p.constant(*c);
            if let Some(declared) = &c.ty {
                sight.each(sight.marks.constant(c), declared, v, &into, &mut |v| out.push(v.clone()));
            }
        }
        let values = Rc::new(out);
        self.asked.borrow_mut().push((sight.under, ty.clone(), values.clone()));
        values
    }
}

/// The lengths of time in a world, as a place under no label knows them.
pub(crate) fn times(marks: Marks<'_>, known: &Known, world: &World) -> Vec<i128> {
    let into = known.holders(&marks.program.prog, |s| *s == Sought::Numbers, || Sought::Numbers);
    let numbers = Around::world(world).numbers(Sight { marks, under: LabelSet::NONE }, &into);
    Nanos::among(&numbers).iter().map(|Nanos(n)| *n).collect()
}

/// Where a draw stands.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Around<'w> {
    /// The call that led to the world.
    pub(crate) call: Option<&'w Event>,
    pub(crate) world: Option<&'w World>,
}

impl<'w> Around<'w> {
    pub(crate) fn world(world: &'w World) -> Self {
        Around { call: None, world: Some(world) }
    }

    /// Every value here that is sought and in `sight`: the arguments of the call, then the states, each value before what
    /// it holds.
    fn each(&self, sight: Sight<'_>, into: &Holders, f: &mut dyn FnMut(&'w Value)) {
        let (p, marks) = (&sight.marks.program.prog, sight.marks);
        if let Some((call, rule)) = self.call.and_then(|call| Some((call, call.rule()?))) {
            let args = p.rule(rule).params.iter().zip(&call.args);
            args.for_each(|(x, v)| sight.each(marks.param(x), &x.ty, v, into, f));
        }
        if let Some(world) = self.world {
            p.states.iter().zip(&world.states).for_each(|(s, v)| sight.each(marks.state(s), &s.ty, v, into, f));
        }
    }

    fn values(&self, sight: Sight<'_>, into: &Holders) -> Vec<&'w Value> {
        let mut out = Vec::new();
        self.each(sight, into, &mut |v| out.push(v));
        out
    }

    fn numbers(&self, sight: Sight<'_>, into: &Holders) -> Numbers {
        let mut out = Numbers::default();
        self.each(sight, into, &mut |v| out.add(v));
        out
    }

    fn texts(&self, sight: Sight<'_>, into: &Holders) -> Vec<&'w str> {
        let mut out = Vec::new();
        self.each(sight, into, &mut |v| {
            if let Value::Text(x) = v {
                out.push(&**x);
            }
        });
        out
    }
}

/// What is around the draws of one call or one world, each kind of value looked for once by each set of labels.
#[derive(Debug)]
pub(crate) struct There<'w> {
    around: Around<'w>,
    known: &'w Known,
    values: Vec<(LabelSet, Ty, Vec<&'w Value>)>,
    numbers: [Option<Numbers>; LabelSet::ALL.len()],
    texts: [Option<Vec<&'w str>>; LabelSet::ALL.len()],
}

impl<'w> There<'w> {
    pub(crate) fn new(around: Around<'w>, known: &'w Known) -> Self {
        There { around, known, values: Vec::new(), numbers: Default::default(), texts: Default::default() }
    }

    /// The values that stand at exactly the type `ty`.
    pub(crate) fn of(&mut self, sight: Sight<'_>, ty: &Ty) -> &[&'w Value] {
        let at = self.values.iter().position(|(by, t, _)| *by == sight.under && t == ty).unwrap_or_else(|| {
            let into = self.known.holders_of(&sight.marks.program.prog, ty);
            self.values.push((sight.under, ty.clone(), self.around.values(sight, &into)));
            self.values.len() - 1
        });
        &self.values[at].2
    }

    pub(crate) fn numbers(&mut self, sight: Sight<'_>) -> &Numbers {
        self.numbers[sight.at()].get_or_insert_with(|| {
            let p = &sight.marks.program.prog;
            let into = self.known.holders(p, |s| *s == Sought::Numbers, || Sought::Numbers);
            self.around.numbers(sight, &into)
        })
    }

    pub(crate) fn texts(&mut self, sight: Sight<'_>) -> &[&'w str] {
        self.texts[sight.at()].get_or_insert_with(|| {
            let p = &sight.marks.program.prog;
            let into = self.known.holders(p, |s| *s == Sought::Texts, || Sought::Texts);
            self.around.texts(sight, &into)
        })
    }
}

impl Sight<'_> {
    /// Where the lists of this sight stand among those of each.
    pub(crate) fn at(self) -> usize {
        usize::from(self.under.bits())
    }

    /// What is sought of `v`, in a place of type `ty` with these labels, and of all that it holds, as far as it is seen.
    fn each<'v>(self, labels: LabelSet, ty: &Ty, v: &'v Value, into: &Holders, f: &mut dyn FnMut(&'v Value)) {
        if labels.within(self.under) {
            self.inside(ty, v, into, f);
        }
    }

    fn inside<'v>(self, ty: &Ty, v: &'v Value, into: &Holders, f: &mut dyn FnMut(&'v Value)) {
        if !into.may(ty) {
            return;
        }
        if into.is(ty) {
            f(v);
        }
        let mut all = |t: &Ty, xs: &mut dyn Iterator<Item = &'v Value>| {
            if into.may(t) {
                xs.for_each(|x| self.inside(t, x, into, f));
            }
        };
        match (ty, v) {
            (Ty::Where(t, _) | Ty::Len(t, ..) | Ty::Atomic(t) | Ty::Replicated(t, _), v) => self.inside(t, v, into, f),
            (Ty::Option(t), Value::Variant(_, _, xs)) => all(t, &mut xs.iter()),
            (Ty::List(t), Value::List(xs)) | (Ty::Array(t, _), Value::Array(xs)) => all(t, &mut xs.iter()),
            (Ty::Set(t), Value::Set(xs)) => all(t, &mut xs.iter()),
            (Ty::Map(k, t), Value::Map(m)) => {
                for (key, x) in m.iter() {
                    self.inside(k, key, into, f);
                    self.inside(t, x, into, f);
                }
            }
            (Ty::Tuple(ts), Value::Tuple(xs)) => {
                ts.iter().zip(xs.iter()).for_each(|(t, x)| self.inside(t, x, into, f));
            }
            (Ty::Named(id, args), v) => match (&self.marks.program.prog.ty(*id).def, v) {
                (TypeDef::Alias(t), v) => self.inside(&t.subst(args), v, into, f),
                (TypeDef::Record(fields), Value::Record(_, xs)) => self.parts(fields, args, xs, into, f),
                (TypeDef::Sum(vs), Value::Variant(_, tag, xs)) => {
                    if let Some(variant) = vs.get(*tag as usize) {
                        self.parts(&variant.fields, args, xs, into, f);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn parts<'v>(
        self,
        fields: &[Field],
        args: &[TyArg],
        xs: &'v [Value],
        into: &Holders,
        f: &mut dyn FnMut(&'v Value),
    ) {
        for (field, x) in fields.iter().zip(xs) {
            self.each(self.marks.field(field), &field.ty.subst(args), x, into, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::{Number, Whole};
    use spec_lang_engine::display::show;

    /// The state `m.s` of a program at its initial world, and every value in it with its type.
    #[test]
    fn a_value_comes_before_what_it_holds_and_each_at_its_own_type() {
        const SRC: &str = "
            type No = 1..=99;
            type Name = Text where self.size > 0;
            type Way = On(no: No) | Off;
            type Row(no: No, name: Name, way: Option[Way]);
            state s: Map[No, (Row, List[Int])] = Map(7 -> (Row(8, name: \"a\", way: Some(On(9))), [1, 1]), 5 -> (Row(6, name: \"b\", way: none), []));
        ";
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), SRC.into())]);
        let program = spec_lang_types::Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
        let p = &program.prog;
        let world = spec_lang_engine::Interp::new(&program).unwrap().world.clone();
        let around = Around::world(&world);
        let sight = Sight { marks: Marks::new(&program), under: LabelSet::NONE };
        let named = |name: &str| {
            let id = p.types.iter().position(|t| t.info.name == name).unwrap();
            Ty::Named(TypeId(u32::try_from(id).unwrap()), Vec::new())
        };
        let into = |sought| Holders::of(p, sought);
        let shown = |ty: &Ty| {
            around.values(sight, &into(Sought::At(ty.clone()))).iter().map(|v| show(p, v)).collect::<Vec<_>>()
        };
        assert_eq!(shown(&named("No")), ["5", "6", "7", "8", "9"]);
        assert_eq!(shown(&named("Name")), ["\"b\"", "\"a\""]);
        assert_eq!(shown(&named("Way")), ["On(9)"]);
        assert_eq!(shown(&named("Row")).len(), 2);
        // A value stands at each type on the way: `No` is a range, and only the items of the list stand at `Int`.
        assert_eq!(shown(&Ty::Int), ["1", "1"]);
        let ints = |around: Around<'_>| {
            Whole::among(&around.numbers(sight, &into(Sought::Numbers))).iter().map(|Whole(n)| *n).collect::<Vec<_>>()
        };
        assert_eq!(ints(around), [5, 6, 7, 8, 9, 1, 1]);
        assert_eq!(around.texts(sight, &into(Sought::Texts)), ["b", "a"]);
        assert!(ints(Around::default()).is_empty());
    }

    #[test]
    fn a_value_under_a_label_is_seen_only_from_under_it() {
        const SRC: &str = "
            @secret type Pin = Text;
            type Row(name: Text, @pii mail: Text, pin: Pin);
            @secret type Code = Int;
            type Way = On(code: Code) | Off(n: Int);
            state rows: List[Row] = [Row(\"a\", mail: \"b\", pin: \"c\")];
            @pii @secret state both: Text = \"d\";
            state ways: List[Way] = [On(1), Off(2)];
        ";
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), SRC.into())]);
        let program = spec_lang_types::Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
        let world = spec_lang_engine::Interp::new(&program).unwrap().world.clone();
        let around = Around::world(&world);
        let seen = LabelSet::ALL.map(|under| {
            let sight = Sight { marks: Marks::new(&program), under };
            let [numbers, texts] = [Sought::Numbers, Sought::Texts].map(|sought| Holders::of(&program.prog, sought));
            let numbers = around.numbers(sight, &numbers);
            let ints: Vec<_> = Whole::among(&numbers).iter().map(|Whole(n)| *n).collect();
            (around.texts(sight, &texts).concat(), ints)
        });
        let of = |texts: &str, ints: &[i128]| (texts.to_string(), ints.to_vec());
        assert_eq!(seen, [of("a", &[2]), of("ab", &[2]), of("ac", &[1, 2]), of("abcd", &[1, 2])]);
    }
}
