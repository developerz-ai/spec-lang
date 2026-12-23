//! The reference model: what a term is worth, computed the plain way.
//!
//! It shares no code with the kernel but the shape of terms. What the kernel
//! leaves open (functions, a read at an absent key, a field of another
//! constructor) is drawn from the model's seed, so a rule that leans on one
//! choice is false for another.
//!
//! `Int` is quantified over `-REACH..=REACH`. Tests keep their numbers well
//! inside, where that range answers for all integers.

use spec_lang_proof::{Bank, ConId, Op, Sort, SortId, TermId};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const REACH: i128 = 12;

/// How many members the model gives an opaque sort; literals count from 0 and stay below.
pub const ATOMS: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Val {
    Bool(bool),
    Int(i128),
    Atom(u32),
    Data(u32, Vec<Val>),
    Map(BTreeMap<Val, Val>),
    Seq(Vec<Val>),
}

/// A variable of the bank.
pub type Var = (u32, SortId);

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub vars: BTreeMap<Var, Val>,
    pub seed: u64,
}

impl Model {
    /// The truth of a closed `Bool` term.
    pub fn holds(&self, bank: &Bank, t: TermId) -> bool {
        self.eval(bank, t, &mut Vec::new()) == Val::Bool(true)
    }

    pub fn value(&self, bank: &Bank, t: TermId) -> Val {
        self.eval(bank, t, &mut Vec::new())
    }

    fn eval(&self, bank: &Bank, t: TermId, bound: &mut Vec<Val>) -> Val {
        let term = bank.term(t).unwrap();
        let sort = bank.sort_of(t).unwrap();
        let args = &term.args;
        match &term.op {
            Op::True => Val::Bool(true),
            Op::False => Val::Bool(false),
            Op::Not => Val::Bool(!self.truth(bank, args[0], bound)),
            Op::And => Val::Bool(args.iter().all(|&a| self.truth(bank, a, bound))),
            Op::Or => Val::Bool(args.iter().any(|&a| self.truth(bank, a, bound))),
            Op::Eq => Val::Bool(self.eval(bank, args[0], bound) == self.eval(bank, args[1], bound)),
            Op::Ite => self.eval(bank, args[if self.truth(bank, args[0], bound) { 1 } else { 2 }], bound),
            Op::Int(n) => Val::Int(*n),
            Op::Add => Val::Int(args.iter().map(|&a| self.int(bank, a, bound)).sum()),
            Op::Scale(n) => Val::Int(n * self.int(bank, args[0], bound)),
            Op::Mod(m) => {
                let a = self.int(bank, args[0], bound);
                let floor = a.div_euclid(*m) - i128::from(*m < 0 && a.rem_euclid(*m) != 0);
                Val::Int(a - m * floor)
            }
            Op::Le => Val::Bool(self.int(bank, args[0], bound) <= self.int(bank, args[1], bound)),
            Op::Var(n, s) => self.vars.get(&(*n, *s)).unwrap_or_else(|| panic!("no value for variable {n}")).clone(),
            Op::Lit(n, _) => {
                assert!(*n < ATOMS, "a literal the model has no room for");
                Val::Atom(*n)
            }
            Op::App(f, _) => {
                let values: Vec<Val> = args.iter().map(|&a| self.eval(bank, a, bound)).collect();
                let sorts: Vec<u32> = args.iter().map(|&a| bank.sort_of(a).unwrap().0).collect();
                self.some(bank, sort, &("app", f, sorts, values))
            }
            Op::Con(c) => Val::Data(c.0, args.iter().map(|&a| self.eval(bank, a, bound)).collect()),
            Op::Sel(c, n) => match self.eval(bank, args[0], bound) {
                Val::Data(d, fields) if d == c.0 => fields[*n as usize].clone(),
                other => self.some(bank, sort, &("sel", c.0, n, other)),
            },
            Op::Is(c) => Val::Bool(matches!(self.eval(bank, args[0], bound), Val::Data(d, _) if d == c.0)),
            Op::Empty(s) => match bank.sort_at(*s).unwrap() {
                Sort::Map(..) => Val::Map(BTreeMap::new()),
                _ => Val::Seq(Vec::new()),
            },
            Op::Has => {
                let member = self.eval(bank, args[1], bound);
                Val::Bool(match self.eval(bank, args[0], bound) {
                    Val::Map(m) => m.contains_key(&member),
                    Val::Seq(s) => s.contains(&member),
                    other => panic!("`Has` of {other:?}"),
                })
            }
            Op::Get => {
                let key = self.eval(bank, args[1], bound);
                let absent = |key: &Val| self.some(bank, sort, &("get", bank.sort_of(args[0]).unwrap().0, key));
                self.map(bank, args[0], bound).get(&key).cloned().unwrap_or_else(|| absent(&key))
            }
            Op::Store => {
                let mut map = self.map(bank, args[0], bound);
                map.insert(self.eval(bank, args[1], bound), self.eval(bank, args[2], bound));
                Val::Map(map)
            }
            Op::Remove => {
                let mut map = self.map(bank, args[0], bound);
                map.remove(&self.eval(bank, args[1], bound));
                Val::Map(map)
            }
            Op::Push => {
                let mut seq = self.seq(bank, args[0], bound);
                seq.push(self.eval(bank, args[1], bound));
                Val::Seq(seq)
            }
            Op::Concat => {
                let mut seq = self.seq(bank, args[0], bound);
                seq.extend(self.seq(bank, args[1], bound));
                Val::Seq(seq)
            }
            Op::Forall(s) => Val::Bool(quantified(bank, *s).into_iter().all(|v| self.under(bank, args[0], v, bound))),
            Op::Exists(s) => Val::Bool(quantified(bank, *s).into_iter().any(|v| self.under(bank, args[0], v, bound))),
            Op::Bound(n, _) => bound[bound.len() - 1 - *n as usize].clone(),
            Op::Agg => {
                let members: Vec<Vec<Val>> = match self.eval(bank, args[0], bound) {
                    Val::Map(m) => m.into_iter().map(|(k, v)| vec![k, v]).collect(),
                    Val::Seq(s) => s.into_iter().map(|x| vec![x]).collect(),
                    other => panic!("`Agg` of {other:?}"),
                };
                let mut sum = 0;
                for member in members {
                    let depth = bound.len();
                    bound.extend(member);
                    sum += self.int(bank, args[1], bound);
                    bound.truncate(depth);
                }
                Val::Int(sum)
            }
        }
    }

    fn under(&self, bank: &Bank, body: TermId, value: Val, bound: &mut Vec<Val>) -> bool {
        bound.push(value);
        let truth = self.truth(bank, body, bound);
        bound.pop();
        truth
    }

    fn truth(&self, bank: &Bank, t: TermId, bound: &mut Vec<Val>) -> bool {
        match self.eval(bank, t, bound) {
            Val::Bool(b) => b,
            other => panic!("{other:?} is no Bool"),
        }
    }

    fn int(&self, bank: &Bank, t: TermId, bound: &mut Vec<Val>) -> i128 {
        match self.eval(bank, t, bound) {
            Val::Int(n) => n,
            other => panic!("{other:?} is no Int"),
        }
    }

    fn map(&self, bank: &Bank, t: TermId, bound: &mut Vec<Val>) -> BTreeMap<Val, Val> {
        match self.eval(bank, t, bound) {
            Val::Map(m) => m,
            other => panic!("{other:?} is no map"),
        }
    }

    fn seq(&self, bank: &Bank, t: TermId, bound: &mut Vec<Val>) -> Vec<Val> {
        match self.eval(bank, t, bound) {
            Val::Seq(s) => s,
            other => panic!("{other:?} is no sequence"),
        }
    }

    /// The value the seed gives to something the kernel says nothing about.
    fn some(&self, bank: &Bank, sort: SortId, what: &impl Hash) -> Val {
        let mut hasher = DefaultHasher::new();
        (self.seed, what).hash(&mut hasher);
        let values = domain(bank, sort);
        values[(hasher.finish() % values.len() as u64) as usize].clone()
    }
}

/// The small values a variable of the sort is tried at.
pub fn domain(bank: &Bank, sort: SortId) -> Vec<Val> {
    values(bank, sort, 2, 2)
}

/// The values a quantifier ranges over.
fn quantified(bank: &Bank, sort: SortId) -> Vec<Val> {
    values(bank, sort, REACH, 2)
}

fn values(bank: &Bank, sort: SortId, reach: i128, depth: u32) -> Vec<Val> {
    match *bank.sort_at(sort).unwrap() {
        Sort::Bool => vec![Val::Bool(false), Val::Bool(true)],
        Sort::Int => (-reach..=reach).map(Val::Int).collect(),
        Sort::Opaque(_) => (0..ATOMS).map(Val::Atom).collect(),
        Sort::Data(_) => {
            let mut all = Vec::new();
            for &con in bank.cons_of(sort).unwrap() {
                all.extend(built(bank, con, reach, depth));
            }
            all
        }
        // At most three keys and three values, so 64 maps.
        Sort::Map(k, v) => {
            let (keys, mut held) = (values(bank, k, 1, depth), values(bank, v, 1, depth));
            held.truncate(3);
            let mut all = vec![BTreeMap::new()];
            for key in keys.into_iter().take(3) {
                for map in all.clone() {
                    all.extend(held.iter().map(|value| {
                        let mut map = map.clone();
                        map.insert(key.clone(), value.clone());
                        map
                    }));
                }
            }
            all.into_iter().map(Val::Map).collect()
        }
        // At most two places and four elements.
        Sort::Seq(e) => {
            let elements: Vec<Val> = values(bank, e, 1, depth).into_iter().take(4).collect();
            let mut all = vec![Vec::new()];
            all.extend(elements.iter().map(|x| vec![x.clone()]));
            all.extend(elements.iter().flat_map(|x| elements.iter().map(move |y| vec![x.clone(), y.clone()])));
            all.into_iter().map(Val::Seq).collect()
        }
    }
}

fn built(bank: &Bank, con: ConId, reach: i128, depth: u32) -> Vec<Val> {
    let mut rows = vec![Vec::new()];
    for &field in bank.fields_of(con).unwrap() {
        let below = if depth > 0 { values(bank, field, reach.min(1), depth - 1) } else { Vec::new() };
        rows = rows
            .iter()
            .flat_map(|row: &Vec<Val>| {
                below.iter().map(move |value| {
                    let mut row = row.clone();
                    row.push(value.clone());
                    row
                })
            })
            .collect();
    }
    rows.into_iter().map(|fields| Val::Data(con.0, fields)).collect()
}

/// The free variables of these terms.
pub fn free(bank: &Bank, terms: &[TermId]) -> BTreeSet<Var> {
    let mut seen = BTreeSet::new();
    let mut vars = BTreeSet::new();
    let mut work = terms.to_vec();
    while let Some(t) = work.pop() {
        if seen.insert(t) {
            let term = bank.term(t).unwrap();
            if let Op::Var(n, s) = term.op {
                vars.insert((n, s));
            }
            work.extend(&term.args);
        }
    }
    vars
}

/// Every assignment of small values to `vars`, each with `seeds` choices of what the kernel leaves open.
pub fn models(bank: &Bank, vars: &BTreeSet<Var>, seeds: u64) -> Vec<Model> {
    let mut all = vec![BTreeMap::new()];
    for &(n, sort) in vars {
        let values = domain(bank, sort);
        all = all
            .iter()
            .flat_map(|row: &BTreeMap<Var, Val>| {
                values.iter().map(move |value| {
                    let mut row = row.clone();
                    row.insert((n, sort), value.clone());
                    row
                })
            })
            .collect();
        assert!(all.len() <= 300_000, "{} assignments: too many variables for an exhaustive test", all.len());
    }
    all.into_iter().flat_map(|vars| (0..seeds).map(move |seed| Model { vars: vars.clone(), seed })).collect()
}

/// Whether some value of the made-up variables `fresh` makes `fact` true in `model`; gives the model with it.
pub fn extend(bank: &Bank, model: &Model, fact: TermId, fresh: &[Var]) -> Option<Model> {
    let Some((&(n, sort), rest)) = fresh.split_first() else {
        return model.holds(bank, fact).then(|| model.clone());
    };
    quantified(bank, sort).into_iter().find_map(|value| {
        let mut model = model.clone();
        model.vars.insert((n, sort), value);
        extend(bank, &model, fact, rest)
    })
}
