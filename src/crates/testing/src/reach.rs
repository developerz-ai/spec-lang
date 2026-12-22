//! The values a draw may take again because they are there already: in the world, and in the call that led to it.

use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::*;
use std::cell::RefCell;
use std::rc::Rc;

/// What the check that runs mentions, its constants as values with their types.
#[derive(Debug, Default)]
pub(crate) struct Known {
    pub(crate) mentions: Mentions,
    consts: Vec<(Ty, Value)>,
    /// What was asked for once.
    asked: RefCell<Vec<(Ty, Rc<Vec<Value>>)>>,
}

impl Known {
    pub(crate) fn new(mentions: Mentions, consts: Vec<(Ty, Value)>) -> Self {
        Known { mentions, consts, asked: RefCell::default() }
    }

    /// The values of the constants that stand at exactly the type `ty`.
    pub(crate) fn of(&self, p: &Program, ty: &Ty) -> Rc<Vec<Value>> {
        if let Some((_, values)) = self.asked.borrow().iter().find(|(t, _)| t == ty) {
            return values.clone();
        }
        let mut out = Vec::new();
        for (t, v) in &self.consts {
            each(p, t, v, &mut |t, v| {
                if t == ty {
                    out.push(v.clone());
                }
            });
        }
        let values = Rc::new(out);
        self.asked.borrow_mut().push((ty.clone(), values.clone()));
        values
    }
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

    /// Every value here with the type it stands at: the arguments of the call, then the states, each value before
    /// what it holds.
    fn each(&self, p: &Program, f: &mut dyn FnMut(&Ty, &'w Value)) {
        if let Some((call, rule)) = self.call.and_then(|call| Some((call, call.rule()?))) {
            p.rule(rule).params.iter().zip(&call.args).for_each(|(x, v)| each(p, &x.ty, v, f));
        }
        if let Some(world) = self.world {
            p.states.iter().zip(&world.states).for_each(|(s, v)| each(p, &s.ty, v, f));
        }
    }

    /// Those that stand at exactly the type `ty`.
    fn of(&self, p: &Program, ty: &Ty) -> Vec<&'w Value> {
        let mut out = Vec::new();
        self.each(p, &mut |t, v| {
            if t == ty {
                out.push(v);
            }
        });
        out
    }

    /// The whole numbers.
    fn ints(&self, p: &Program) -> Vec<i128> {
        let mut out = Vec::new();
        self.each(p, &mut |t, v| {
            if let (Ty::Int | Ty::Range(_), Value::Int(n)) = (t, v) {
                out.push(*n);
            }
        });
        out
    }

    /// The lengths of time, in nanoseconds.
    fn times(&self, p: &Program) -> Vec<i128> {
        let mut out = Vec::new();
        self.each(p, &mut |t, v| {
            if let (Ty::Time | Ty::Range(_), Value::Time(n)) = (t, v) {
                out.push(*n);
            }
        });
        out
    }

    fn texts(&self, p: &Program) -> Vec<&'w str> {
        let mut out = Vec::new();
        self.each(p, &mut |t, v| {
            if let (Ty::Text, Value::Text(x)) = (t, v) {
                out.push(&**x);
            }
        });
        out
    }
}

/// What is around the draws of one call or one world, each kind of value looked for once.
#[derive(Debug)]
pub(crate) struct There<'w> {
    around: Around<'w>,
    values: Vec<(Ty, Vec<&'w Value>)>,
    ints: Option<Vec<i128>>,
    times: Option<Vec<i128>>,
    texts: Option<Vec<&'w str>>,
}

impl<'w> There<'w> {
    pub(crate) fn new(around: Around<'w>) -> Self {
        There { around, values: Vec::new(), ints: None, times: None, texts: None }
    }

    /// [`Around::of`].
    pub(crate) fn of(&mut self, p: &Program, ty: &Ty) -> &[&'w Value] {
        let at = self.values.iter().position(|(t, _)| t == ty).unwrap_or_else(|| {
            self.values.push((ty.clone(), self.around.of(p, ty)));
            self.values.len() - 1
        });
        &self.values[at].1
    }

    /// [`Around::ints`].
    pub(crate) fn ints(&mut self, p: &Program) -> &[i128] {
        self.ints.get_or_insert_with(|| self.around.ints(p))
    }

    /// [`Around::times`].
    pub(crate) fn times(&mut self, p: &Program) -> &[i128] {
        self.times.get_or_insert_with(|| self.around.times(p))
    }

    /// [`Around::texts`].
    pub(crate) fn texts(&mut self, p: &Program) -> &[&'w str] {
        self.texts.get_or_insert_with(|| self.around.texts(p))
    }
}

fn each<'v>(p: &Program, ty: &Ty, v: &'v Value, f: &mut dyn FnMut(&Ty, &'v Value)) {
    f(ty, v);
    match (ty, v) {
        (Ty::Where(t, _) | Ty::Len(t, ..) | Ty::Atomic(t) | Ty::Replicated(t, _), v) => each(p, t, v, f),
        (Ty::Option(t), Value::Variant(_, _, xs)) => xs.iter().for_each(|x| each(p, t, x, f)),
        (Ty::List(t), Value::List(xs)) => xs.iter().for_each(|x| each(p, t, x, f)),
        (Ty::Set(t), Value::Set(xs)) => xs.iter().for_each(|x| each(p, t, x, f)),
        (Ty::Map(k, t), Value::Map(m)) => {
            for (key, x) in m.iter() {
                each(p, k, key, f);
                each(p, t, x, f);
            }
        }
        (Ty::Tuple(ts), Value::Tuple(xs)) => ts.iter().zip(xs.iter()).for_each(|(t, x)| each(p, t, x, f)),
        (Ty::Named(id, args), v) => match (&p.ty(*id).def, v) {
            (TypeDef::Alias(t), v) => each(p, &t.subst(args), v, f),
            (TypeDef::Record(fields), Value::Record(_, xs)) => parts(p, fields, args, xs, f),
            (TypeDef::Sum(vs), Value::Variant(_, tag, xs)) => {
                if let Some(variant) = vs.get(*tag as usize) {
                    parts(p, &variant.fields, args, xs, f);
                }
            }
            _ => {}
        },
        _ => {}
    }
}

fn parts<'v>(p: &Program, fields: &[Field], args: &[TyArg], xs: &'v [Value], f: &mut dyn FnMut(&Ty, &'v Value)) {
    for (field, x) in fields.iter().zip(xs) {
        each(p, &field.ty.subst(args), x, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let named = |name: &str| {
            let id = p.types.iter().position(|t| t.info.name == name).unwrap();
            Ty::Named(TypeId(u32::try_from(id).unwrap()), Vec::new())
        };
        let shown = |ty: &Ty| around.of(p, ty).iter().map(|v| show(p, v)).collect::<Vec<_>>();
        assert_eq!(shown(&named("No")), ["5", "6", "7", "8", "9"]);
        assert_eq!(shown(&named("Name")), ["\"b\"", "\"a\""]);
        assert_eq!(shown(&named("Way")), ["On(9)"]);
        assert_eq!(shown(&named("Row")).len(), 2);
        // A value stands at each type on the way: `No` is a range, and only the items of the list stand at `Int`.
        assert_eq!(shown(&Ty::Int), ["1", "1"]);
        assert_eq!(around.ints(p), [5, 6, 7, 8, 9, 1, 1]);
        assert_eq!(around.texts(p), ["b", "a"]);
        assert!(Around::default().ints(p).is_empty());
    }
}
