//! Sorts, operators, and the [`Bank`] that holds terms.
//!
//! A term is an operator on earlier terms. The bank gives equal terms one id
//! and refuses an ill-sorted one, so every id it hands out is a well-sorted
//! term, and an argument's id is always below the id of the term it is in.
//! `linear.rs` and `closure.rs` lean on that order.

use crate::budget::spend;
use crate::fault::Fault;
use std::collections::{BTreeMap, BTreeSet};

/// A sort of a [`Bank`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SortId(pub u32);

/// A term of a [`Bank`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TermId(pub u32);

/// A constructor of a [`Bank`]; it names its data sort too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConId(pub u32);

/// What a term ranges over. A set is a map to a data sort with one value:
/// then membership, extensionality and sums need no second set of rules.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Bool,
    Int,
    /// Values with equality and nothing else: text, an id, a float.
    Opaque(u32),
    /// A record, sum, option, tuple: see [`Bank::declare`].
    Data(u32),
    Map(SortId, SortId),
    Seq(SortId),
}

/// An operator. Its meaning is given on the values of its arguments, in order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    True,
    False,
    Not,
    /// All of them; of none, true.
    And,
    /// Any of them; of none, false.
    Or,
    /// Two values of one sort are the same.
    Eq,
    /// `Ite(c, a, b)`: `a` when `c`, else `b`. Of any sort.
    Ite,
    Int(i128),
    /// The sum; of none, 0.
    Add,
    /// The argument times a constant.
    Scale(i128),
    /// The remainder by a constant that is not 0, with the constant's sign: `a - m * floor(a / m)`.
    Mod(i128),
    /// The first is at most the second.
    Le,
    /// A free variable: an input, or a name a rule made up.
    Var(u32, SortId),
    /// The n-th named value of an opaque sort. Different numbers, different values.
    Lit(u32, SortId),
    /// A function nothing is known about, named by its number, its argument sorts and its result sort.
    App(u32, SortId),
    /// A constructor on its fields.
    Con(ConId),
    /// A field of a value of that constructor. Of another constructor: a value that depends on it, never said which.
    Sel(ConId, u32),
    /// The value was built by that constructor.
    Is(ConId),
    /// The empty map or sequence of that sort.
    Empty(SortId),
    /// `Has(m, k)`: the key is in the map. `Has(s, x)`: the element is in the sequence.
    Has,
    /// `Get(m, k)`: the value at the key. At an absent key: a value that depends on the key and the sort, never said which.
    Get,
    /// `Store(m, k, v)`: the map with `v` at `k`, whether or not `k` was there.
    Store,
    /// `Remove(m, k)`: the map without `k`.
    Remove,
    /// `Push(s, x)`: the sequence and then `x`.
    Push,
    /// One sequence and then the other.
    Concat,
    /// The body is true for every value of the sort.
    Forall(SortId),
    /// The body is true for some value of the sort.
    Exists(SortId),
    /// The variable that many binders out, and its sort. The innermost is 0.
    Bound(u32, SortId),
    /// `Agg(c, w)`: the sum of the weight `w` over the members of `c`, repeats counted.
    /// In `w`, over a map: `Bound(0)` is the value, `Bound(1)` the key; over a sequence `Bound(0)` is the element.
    Agg,
}

/// An operator and its arguments. A binder's body is its last argument.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Term {
    pub op: Op,
    pub args: Vec<TermId>,
}

/// A term with what the bank worked out about it.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub term: Term,
    pub sort: SortId,
    /// The bound variables that no binder in the term binds, counted from outside it, in order.
    pub loose: Vec<(u32, SortId)>,
    /// Above the number of every [`Op::Var`] in the term, 0 for none.
    pub vars: u64,
}

#[derive(Clone, Debug)]
struct Con {
    data: SortId,
    fields: Vec<SortId>,
}

/// Every sort, constructor and term of a problem.
#[derive(Clone, Debug)]
pub struct Bank {
    sorts: Vec<Sort>,
    sort_ids: BTreeMap<Sort, SortId>,
    /// The constructors of each data sort, `None` while it is only declared.
    datas: BTreeMap<SortId, Option<Vec<ConId>>>,
    cons: Vec<Con>,
    terms: Vec<Entry>,
    term_ids: BTreeMap<Term, TermId>,
    /// What [`Bank::add`] may still take: see [`crate::Budget::cells`].
    pub(crate) cells: u64,
}

impl Default for Bank {
    fn default() -> Bank {
        Bank::new()
    }
}

impl Bank {
    pub const BOOL: SortId = SortId(0);
    pub const INT: SortId = SortId(1);
    pub const FALSE: TermId = TermId(0);
    pub const TRUE: TermId = TermId(1);

    /// A bank that holds the constants above and nothing else.
    pub fn new() -> Bank {
        let truth = |op| Entry { term: Term { op, args: Vec::new() }, sort: Bank::BOOL, loose: Vec::new(), vars: 0 };
        let terms = vec![truth(Op::False), truth(Op::True)];
        Bank {
            sorts: vec![Sort::Bool, Sort::Int],
            sort_ids: BTreeMap::from([(Sort::Bool, Bank::BOOL), (Sort::Int, Bank::INT)]),
            datas: BTreeMap::new(),
            cons: Vec::new(),
            term_ids: BTreeMap::from([(terms[0].term.clone(), Bank::FALSE), (terms[1].term.clone(), Bank::TRUE)]),
            terms,
            cells: u64::MAX,
        }
    }

    // ---- sorts

    /// The id of a sort. A data sort has one after [`Bank::declare`].
    pub fn sort(&mut self, sort: Sort) -> Result<SortId, Fault> {
        if let Some(&id) = self.sort_ids.get(&sort) {
            return Ok(id);
        }
        match sort {
            Sort::Bool | Sort::Int | Sort::Opaque(_) => {}
            Sort::Data(_) => return Err(Fault::Needs("a declared data sort")),
            Sort::Map(k, v) => _ = (self.sort_at(k)?, self.sort_at(v)?),
            Sort::Seq(e) => _ = self.sort_at(e)?,
        }
        self.new_sort(sort)
    }

    fn new_sort(&mut self, sort: Sort) -> Result<SortId, Fault> {
        let id = SortId(next(self.sorts.len())?);
        self.sorts.push(sort.clone());
        self.sort_ids.insert(sort, id);
        Ok(id)
    }

    pub fn sort_at(&self, id: SortId) -> Result<&Sort, Fault> {
        self.sorts.get(id.0 as usize).ok_or(Fault::NoSort(id))
    }

    /// A data sort whose constructors follow by [`Bank::define`], so that they can mention it.
    pub fn declare(&mut self) -> Result<SortId, Fault> {
        let id = self.new_sort(Sort::Data(next(self.datas.len())?))?;
        self.datas.insert(id, None);
        Ok(id)
    }

    /// The constructors of a declared data sort, each with the sorts of its fields. Once only.
    pub fn define(&mut self, data: SortId, cons: &[&[SortId]]) -> Result<Vec<ConId>, Fault> {
        for &field in cons.iter().copied().flatten() {
            self.sort_at(field)?;
        }
        let slot = self.datas.get_mut(&data).ok_or(Fault::Needs("a declared data sort"))?;
        if slot.is_some() {
            return Err(Fault::Redefined(data));
        }
        let mut ids = Vec::new();
        for fields in cons {
            ids.push(ConId(next(self.cons.len())?));
            self.cons.push(Con { data, fields: fields.to_vec() });
        }
        *slot = Some(ids.clone());
        Ok(ids)
    }

    /// The constructors of a data sort, in the order they were defined.
    pub fn cons_of(&self, data: SortId) -> Result<&[ConId], Fault> {
        self.datas.get(&data).and_then(Option::as_deref).ok_or(Fault::Needs("a defined data sort"))
    }

    /// The sorts of a constructor's fields.
    pub fn fields_of(&self, con: ConId) -> Result<&[SortId], Fault> {
        Ok(&self.con(con)?.fields)
    }

    fn con(&self, con: ConId) -> Result<&Con, Fault> {
        self.cons.get(con.0 as usize).ok_or(Fault::NoCon(con))
    }

    /// Every data sort has a value. The rules that make up a variable, and
    /// reading at an absent key, are sound only then. A value is a finite
    /// tree, so a sort has one when a constructor's fields all have one, and
    /// the search ends when a round finds no more.
    pub(crate) fn all_inhabited(&self) -> Result<(), Fault> {
        let mut empty: BTreeSet<SortId> = self.datas.keys().copied().collect();
        loop {
            let before = empty.len();
            for con in &self.cons {
                if !con.fields.iter().any(|f| empty.contains(f)) {
                    empty.remove(&con.data);
                }
            }
            if empty.len() == before {
                break;
            }
        }
        empty.first().map_or(Ok(()), |&sort| Err(Fault::Empty(sort)))
    }

    // ---- terms

    /// How many terms there are. They are numbered from 0.
    pub fn size(&self) -> usize {
        self.terms.len()
    }

    /// The terms from number `from` on, as a [`crate::Cert`] lists them.
    pub fn terms_from(&self, from: usize) -> Vec<Term> {
        self.terms.iter().skip(from).map(|e| e.term.clone()).collect()
    }

    pub fn term(&self, id: TermId) -> Result<&Term, Fault> {
        Ok(&self.entry(id)?.term)
    }

    pub fn sort_of(&self, id: TermId) -> Result<SortId, Fault> {
        Ok(self.entry(id)?.sort)
    }

    /// One above the greatest [`Op::Var`] number in the term, 0 for none.
    pub fn vars(&self, id: TermId) -> Result<u64, Fault> {
        Ok(self.entry(id)?.vars)
    }

    pub(crate) fn entry(&self, id: TermId) -> Result<&Entry, Fault> {
        self.terms.get(id.0 as usize).ok_or(Fault::NoTerm(id))
    }

    /// The term is well-formed on its own: no bound variable without its binder.
    pub(crate) fn closed(&self, id: TermId) -> Result<(), Fault> {
        if self.entry(id)?.loose.is_empty() { Ok(()) } else { Err(Fault::Loose(id)) }
    }

    /// The id of `op` on `args`, or why there is no such term.
    pub fn add(&mut self, op: Op, args: &[TermId]) -> Result<TermId, Fault> {
        let mut cost = 1 + args.len();
        let mut vars = if let Op::Var(n, _) = op { u64::from(n) + 1 } else { 0 };
        for &a in args {
            let entry = self.entry(a)?;
            cost = cost.saturating_add(entry.loose.len());
            vars = vars.max(entry.vars);
        }
        spend(&mut self.cells, cost)?;
        let term = Term { op, args: args.to_vec() };
        if let Some(&id) = self.term_ids.get(&term) {
            return Ok(id);
        }
        let sort = self.sort_term(&term)?;
        let loose = self.loose(&term)?;
        let id = TermId(next(self.terms.len())?);
        self.terms.push(Entry { term: term.clone(), sort, loose, vars });
        self.term_ids.insert(term, id);
        Ok(id)
    }

    /// The sorts a term binds in its last argument, innermost first; none for most.
    pub(crate) fn binds(&self, term: &Term) -> Result<Vec<SortId>, Fault> {
        match (&term.op, term.args.as_slice()) {
            (Op::Forall(s) | Op::Exists(s), _) => Ok(vec![*s]),
            (Op::Agg, [over, _]) => match *self.sort_at(self.sort_of(*over)?)? {
                Sort::Map(k, v) => Ok(vec![v, k]),
                Sort::Seq(e) => Ok(vec![e]),
                _ => Err(Fault::IllSorted),
            },
            _ => Ok(Vec::new()),
        }
    }

    /// The arguments that are not under a binder.
    pub(crate) fn unbound_args<'a>(&self, term: &'a Term) -> &'a [TermId] {
        match (&term.op, term.args.split_last()) {
            (Op::Forall(_) | Op::Exists(_) | Op::Agg, Some((_, rest))) => rest,
            _ => &term.args,
        }
    }

    /// The bound variables left loose by a term, and that a binder finds its own variable at its own sort.
    fn loose(&self, term: &Term) -> Result<Vec<(u32, SortId)>, Fault> {
        if let Op::Bound(n, s) = term.op {
            return Ok(vec![(n, s)]);
        }
        let mut loose = BTreeSet::new();
        for &a in self.unbound_args(term) {
            loose.extend(&self.entry(a)?.loose);
        }
        let binds = self.binds(term)?;
        if let (false, Some(&body)) = (binds.is_empty(), term.args.last()) {
            for &(n, s) in &self.entry(body)?.loose {
                match binds.get(n as usize) {
                    Some(&own) if own == s => {}
                    Some(_) => return Err(Fault::IllSorted),
                    None => _ = loose.insert((n - binds.len() as u32, s)),
                }
            }
        }
        Ok(loose.into_iter().collect())
    }

    /// The sort of a term, from its arguments' sorts. What is not listed is not a term.
    fn sort_term(&self, term: &Term) -> Result<SortId, Fault> {
        const BOOL: SortId = Bank::BOOL;
        const INT: SortId = Bank::INT;
        let sorts = term.args.iter().map(|&a| self.sort_of(a)).collect::<Result<Vec<_>, _>>()?;
        let first = sorts.first().map(|&s| self.sort_at(s)).transpose()?;
        Ok(match (&term.op, sorts.as_slice(), first) {
            (Op::True | Op::False, [], _) => BOOL,
            (Op::Not, [BOOL], _) => BOOL,
            (Op::And | Op::Or, all, _) if all.iter().all(|&s| s == BOOL) => BOOL,
            (Op::Eq, [a, b], _) if a == b => BOOL,
            (Op::Ite, [BOOL, a, b], _) if a == b => *a,
            (Op::Int(_), [], _) => INT,
            (Op::Add, all, _) if all.iter().all(|&s| s == INT) => INT,
            (Op::Scale(_), [INT], _) => INT,
            (Op::Mod(m), [INT], _) if *m != 0 => INT,
            (Op::Le, [INT, INT], _) => BOOL,
            (Op::Var(_, s) | Op::Bound(_, s), [], _) if self.sort_at(*s).is_ok() => *s,
            // Only an opaque sort is known to have room for every literal.
            (Op::Lit(_, s), [], _) if matches!(self.sort_at(*s), Ok(Sort::Opaque(_))) => *s,
            (Op::App(_, s), _, _) if self.sort_at(*s).is_ok() => *s,
            (Op::Con(c), fields, _) if self.con(*c)?.fields == fields => self.con(*c)?.data,
            (Op::Sel(c, n), [s], _) if self.con(*c)?.data == *s => {
                *self.con(*c)?.fields.get(*n as usize).ok_or(Fault::IllSorted)?
            }
            (Op::Is(c), [s], _) if self.con(*c)?.data == *s => BOOL,
            (Op::Empty(s), [], _) if matches!(self.sort_at(*s), Ok(Sort::Map(..) | Sort::Seq(_))) => *s,
            (Op::Has, [_, x], Some(Sort::Map(k, _) | Sort::Seq(k))) if x == k => BOOL,
            (Op::Get, [_, x], Some(Sort::Map(k, v))) if x == k => *v,
            (Op::Store, [m, x, y], Some(Sort::Map(k, v))) if x == k && y == v => *m,
            (Op::Remove, [m, x], Some(Sort::Map(k, _))) if x == k => *m,
            (Op::Push, [s, x], Some(Sort::Seq(e))) if x == e => *s,
            (Op::Concat, [a, b], Some(Sort::Seq(_))) if a == b => *a,
            (Op::Forall(s) | Op::Exists(s), [BOOL], _) if self.sort_at(*s).is_ok() => BOOL,
            (Op::Agg, [_, INT], Some(Sort::Map(..) | Sort::Seq(_))) => INT,
            _ => return Err(Fault::IllSorted),
        })
    }
}

/// The next id of a table with `len` entries.
fn next(len: usize) -> Result<u32, Fault> {
    u32::try_from(len).map_err(|_| Fault::TooMany)
}
