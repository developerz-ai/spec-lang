//! What the interpreters of one program, on however many threads, need not work out twice: its initial world, and each
//! constant that one of them has read.
//!
//! A [`Value`] stays on its thread. What another thread gets is how to make it there, part by part ([`Again`]): that
//! evaluates nothing and asks no claim, and costs nobody a step.

use super::Interp;
use super::constants::Constant;
use super::recall::{closed, quiet};
use crate::machine::Installed;
use crate::value::{RangeValue, Value};
use spec_lang_ir::{ConstId, HandlerId, PretendId, Program};
use spec_lang_types::Typed;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A value with more parts is worked out by each thread: one that holds a part twice has more of them to copy than it
/// has in memory, and holding one twice can be done again and again.
const MOST_PARTS: usize = 100_000;

/// Makes a value once more.
type Again<T = Value> = Box<dyn Fn() -> T + Send + Sync>;

/// What is known of one program. Whoever is given it adds what they find out.
#[derive(Clone, Default)]
pub(super) struct Shared(Arc<Mutex<Known>>);

#[derive(Default)]
struct Known {
    /// Whether there is an initial world.
    begins: Option<bool>,
    start: Option<Arc<Start>>,
    constants: BTreeMap<ConstId, Arc<Again<Constant>>>,
    lookers: Option<Lookers>,
}

/// Which functions look at nothing but their arguments, and which at states too, by [`spec_lang_ir::FnId`].
#[derive(Clone)]
pub(super) struct Lookers {
    pub(super) closed: Arc<[bool]>,
    pub(super) quiet: Arc<[bool]>,
}

struct Start {
    states: Again<Vec<Value>>,
    handlers: Vec<Again<Vec<Value>>>,
    installed: Vec<(HandlerId, PretendId, Again<Vec<Value>>)>,
    /// The constants that working it out has read.
    read: Vec<bool>,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let known = self.known();
        let constants: Vec<&ConstId> = known.constants.keys().collect();
        f.debug_struct("Shared").field("start", &known.start.is_some()).field("constants", &constants).finish()
    }
}

impl Shared {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn begins(&self) -> Option<bool> {
        self.known().begins
    }

    pub(super) fn tell_begins(&self, begins: bool) {
        self.known().begins = Some(begins);
    }

    pub(super) fn lookers(&self, p: &Program, typed: &Typed) -> Lookers {
        let find = || Lookers { closed: closed(p, typed).into(), quiet: quiet(p, typed).into() };
        self.known().lookers.get_or_insert_with(find).clone()
    }

    pub(super) fn constant(&self, c: ConstId) -> Option<Constant> {
        let again = self.known().constants.get(&c).cloned();
        again.map(|again| again())
    }

    /// Tells the others what `c` is, unless they know.
    pub(super) fn tell(&self, c: ConstId, constant: &Constant) {
        if !self.known().constants.contains_key(&c)
            && let Some(value) = Parts::new().value(&constant.value)
        {
            let Constant { steps, depth, reads, .. } = constant.clone();
            let again = move || Constant { value: value(), steps, depth, reads: reads.clone() };
            self.known().constants.insert(c, Arc::new(Box::new(again)));
        }
    }

    /// Tells the others the world that `it` is at, its initial one.
    pub(super) fn tell_start(&self, it: &Interp<'_>) {
        let read = it.constants.read.clone();
        // Whoever starts from it has read them too, and needs their values.
        let all_known = (0u32..).zip(&read).all(|(c, read)| !read || self.known().constants.contains_key(&ConstId(c)));
        if all_known && let Some(start) = Start::of(it, read) {
            self.known().start = Some(Arc::new(start));
        }
    }

    /// Puts `it` at the initial world, if that is known.
    pub(super) fn starts(&self, it: &mut Interp<'_>) -> bool {
        let Some(start) = self.known().start.clone() else { return false };
        it.world.states = (start.states)();
        it.handlers = start.handlers.iter().map(|h| h()).collect();
        let installed = start.installed.iter().map(|(h, p, config)| {
            let begins = it.handlers.get(h.index()).cloned().unwrap_or_default();
            (*h, Installed { pretend: *p, config: config(), begins })
        });
        it.machine.installed = installed.collect();
        it.constants.read.clone_from(&start.read);
        true
    }
}

impl Start {
    fn of(it: &Interp<'_>, read: Vec<bool>) -> Option<Start> {
        // Of a world, only its states can be anything else than at its beginning.
        if !it.world.live.is_empty() || !it.world.devices.is_empty() {
            return None;
        }
        let mut parts = Parts::new();
        let states = parts.values(&it.world.states)?;
        let handlers = it.handlers.iter().map(|h| parts.values(h)).collect::<Option<_>>()?;
        let installed = it.machine.installed.iter();
        let installed =
            installed.map(|(h, i)| Some((*h, i.pretend, parts.values(&i.config)?))).collect::<Option<_>>()?;
        Some(Start { states, handlers, installed, read })
    }
}

/// Goes through a value, and stops where it has too many parts.
struct Parts {
    left: usize,
}

impl Parts {
    fn new() -> Parts {
        Parts { left: MOST_PARTS }
    }

    /// `None` as well for what only a run gives: a function, a world, what is in a trace.
    fn value(&mut self, v: &Value) -> Option<Again> {
        self.left = self.left.checked_sub(1)?;
        Some(match v {
            Value::Unit => Box::new(|| Value::Unit),
            Value::Bool(b) => plain(*b, Value::Bool),
            Value::Int(n) => plain(*n, Value::Int),
            Value::Word(w, n) => plain((*w, *n), |(w, n)| Value::Word(w, n)),
            Value::Float(x) => plain(*x, Value::Float),
            Value::Dec(x) => plain(*x, Value::Dec),
            Value::Time(t) => plain(*t, Value::Time),
            Value::Id(n) => plain(*n, Value::Id),
            Value::Date(d) => plain(*d, Value::Date),
            Value::Text(t) => text(t, Value::Text),
            Value::Url(t) => text(t, Value::Url),
            Value::Token(t) => text(t, Value::Token),
            Value::Bytes(b) => {
                let bytes = b.to_vec();
                Box::new(move || Value::Bytes(bytes.as_slice().into()))
            }
            Value::Qty(amount, dim) => {
                let (amount, dim) = (self.value(amount)?, (**dim).clone());
                Box::new(move || Value::Qty(Rc::new(amount()), Rc::new(dim.clone())))
            }
            Value::List(xs) => of(self.values(xs)?, Value::list),
            Value::Array(xs) => of(self.values(xs)?, |xs| Value::Array(xs.into())),
            Value::Tuple(xs) => of(self.values(&**xs)?, |xs| Value::Tuple(Rc::from(xs))),
            Value::Set(xs) => of(self.values(&**xs)?, |xs| Value::Set(Rc::new(xs.into_iter().collect()))),
            Value::Map(m) => {
                let (keys, values) = (self.values(m.keys())?, self.values(m.values())?);
                Box::new(move || Value::Map(Rc::new(keys().into_iter().zip(values()).collect())))
            }
            Value::Record(t, xs) => {
                let (t, xs) = (*t, self.values(&**xs)?);
                Box::new(move || Value::Record(t, Rc::from(xs())))
            }
            Value::Variant(t, tag, xs) => {
                let (t, tag, xs) = (*t, *tag, self.values(&**xs)?);
                Box::new(move || Value::Variant(t, tag, Rc::from(xs())))
            }
            Value::Range(r) => {
                let (lo, hi, inclusive) = (self.value(&r.lo)?, self.value(&r.hi)?, r.inclusive);
                Box::new(move || Value::Range(Rc::new(RangeValue { lo: lo(), hi: hi(), inclusive })))
            }
            Value::Regex(_)
            | Value::Group(_)
            | Value::Func(_)
            | Value::Failure(_)
            | Value::Event(_)
            | Value::World(_)
            | Value::Step(_)
            | Value::Trace(_) => return None,
        })
    }

    fn values<'v>(&mut self, xs: impl IntoIterator<Item = &'v Value>) -> Option<Again<Vec<Value>>> {
        let xs: Vec<Again> = xs.into_iter().map(|x| self.value(x)).collect::<Option<_>>()?;
        Some(Box::new(move || xs.iter().map(|x| x()).collect()))
    }
}

fn plain<T: Copy + Send + Sync + 'static>(x: T, make: fn(T) -> Value) -> Again {
    Box::new(move || make(x))
}

fn text(t: &str, make: fn(Rc<str>) -> Value) -> Again {
    let t = t.to_string();
    Box::new(move || make(t.as_str().into()))
}

fn of(xs: Again<Vec<Value>>, make: fn(Vec<Value>) -> Value) -> Again {
    Box::new(move || make(xs()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_ir::load_sources;
    use spec_lang_types::Checked;

    const PROGRAM: &str = r#"
type Row(name: Text, cells: List[Int], next: Option[Int]);
type Token = Word(text: Text) | End;
type Tree = Leaf | Two(a: Tree, b: Tree);
fn grown(n: Int) -> Tree = {
  if n == 0 { return Leaf; }
  let below = grown(n - 1);
  return Two(below, below);
}
const start: Int = 2 + 3;
const next: Int = start * 2;
const rows: Map[Text, Row] = Map("a" -> Row("a", cells: [1, start], next: none), "b" -> Row("b", cells: [], next: Some(1)));
const tokens: List[Token] = [Word("x"), End];
const some: Set[Int] = Set(3, 1, 2);
const pair: (Bool, Text) = (true, "é");
const price: Decimal = 1.50;
const late: Time = 3s;
const half: Float = 0.5;
const byte: u8 = 7;
const fee: Money[EUR] = 2.50EUR;
const digits = 1..=start;
const none_yet: Int = [1].find(it > 1) else 0;
const forest: Tree = grown(17);
state at: Int = next;
state seen: Set[Int];
"#;

    fn program() -> Checked {
        Checked::typed(load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]).unwrap()).unwrap()
    }

    /// The world that a run begins at, then what each constant gives and the steps that are left after it.
    fn all(base: &Interp<'_>) -> (String, Vec<(String, u64)>) {
        let mut it = base.fork();
        let world = format!("{:?} {:?} {:?}", it.world, it.handlers, it.machine.installed);
        let ids = (0u32..).zip(&base.prog.consts).map(|(c, _)| ConstId(c));
        (world, ids.map(|c| (format!("{:?}", it.constant(c)), it.steps_left())).collect())
    }

    fn elsewhere<T: Send>(run: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|s| s.spawn(run).join().unwrap())
    }

    /// Whether the constants were read before the others came, or one of them was the first to.
    #[test]
    fn who_comes_after_another_finds_what_it_would_alone() {
        let alone = all(&Interp::new(&program()).unwrap());
        for read_first in [true, false] {
            let p = program();
            let first = Interp::new(&p).unwrap();
            if read_first {
                all(&first);
            }
            let there = || all(&Interp::new(&p).unwrap());
            assert_eq!(elsewhere(there), alone, "read first: {read_first}");
            assert_eq!(elsewhere(there), alone, "read first: {read_first}, the second to come");
            assert_eq!(all(&first), alone, "read first: {read_first}, the first of all");
        }
    }

    #[test]
    fn what_shares_its_parts_is_worked_out_by_each() {
        let p = program();
        all(&Interp::new(&p).unwrap());
        let shared: &Shared = p.found().unwrap();
        let known: Vec<ConstId> = shared.known().constants.keys().copied().collect();
        let names: Vec<&str> = p.prog.consts.iter().map(|c| c.info.name.as_str()).collect();
        let told: Vec<&str> = known.iter().map(|c| names[c.index()]).collect();
        let but_one: Vec<&str> = names.iter().copied().filter(|n| *n != "forest").collect();
        assert_eq!(told, but_one);
        assert!(shared.known().start.is_some());
    }
}
