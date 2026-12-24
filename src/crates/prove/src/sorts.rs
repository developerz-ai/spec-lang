//! The sort of every type, and the constructors of what is built. **Trusted**, with `encode`.
//!
//! | Type | Sort |
//! |---|---|
//! | `Bool`; whatever is stored as an `Int` | `Bool`; `Int`, unbounded |
//! | `Text`, `Url`, `Token` | opaque: two are equal or not, and each literal is another one |
//! | `Float`, an unrounded decimal | opaque, each its own |
//! | a record, a sum, `Option`, a tuple, a range, a reply, `()` | data |
//! | `Map[K, V]`, `Set[T]`, `List[T]` | a map, a map to `()`, a sequence |
//! | `Bytes` | the sequence of its bytes, each an `Int` |
//! | a failure | data: one constructor for each error the program names, and one for any other |

use crate::term::{Made, Terms};
use spec_lang_ir::TypeId;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::{LTy, Lir, TypeDef, walk};
use spec_lang_proof::{Bank, ConId, Fault, Op, Sort, SortId, TermId};
use std::collections::{BTreeMap, BTreeSet};

/// The sorts of one program's types.
#[derive(Debug)]
pub struct Sorts<'l> {
    pub lir: &'l Lir,
    of: BTreeMap<LTy, SortId>,
    cons: BTreeMap<SortId, Vec<ConId>>,
    pub text: SortId,
    pub failure: SortId,
    failures: BTreeMap<(String, Vec<LTy>), ConId>,
    /// An error nothing in the program names, told apart by a number.
    pub other_failure: ConId,
    pub unit: TermId,
    texts: Vec<String>,
}

const TEXT: u32 = 0;
const FLOAT: u32 = 1;
const EXACT: u32 = 2;
const DATA: u32 = 3;
/// Values no term is made of.
const FOREIGN: u32 = 4;

/// What an operation can fail with that no `fail` of the program names.
const BUILT_IN: [&str; 3] = ["Missing", "DivByZero", "Uneven"];

impl<'l> Sorts<'l> {
    pub fn new(lir: &'l Lir, terms: &mut Terms) -> Made<Sorts<'l>> {
        let text = terms.bank.sort(Sort::Opaque(TEXT))?;
        let failure = terms.bank.declare()?;
        let unit_sort = terms.bank.declare()?;
        let unit = terms.bank.define(unit_sort, &[&[]])?[0];
        let unit = terms.bank.add(Op::Con(unit), &[])?;
        let mut sorts = Sorts {
            lir,
            of: BTreeMap::from([(LTy::Unit, unit_sort), (LTy::Failure, failure)]),
            cons: BTreeMap::new(),
            text,
            failure,
            failures: BTreeMap::new(),
            other_failure: ConId(0),
            unit,
            texts: Vec::new(),
        };
        sorts.cons.insert(unit_sort, terms.bank.cons_of(unit_sort)?.to_vec());
        let named = failures(lir);
        let mut fields = Vec::new();
        for (_, types) in &named {
            let of: Made<Vec<SortId>> = types.iter().map(|t| sorts.sort(terms, t)).collect();
            fields.push(of?);
        }
        fields.push(vec![Bank::INT]);
        let shapes: Vec<&[SortId]> = fields.iter().map(Vec::as_slice).collect();
        let cons = terms.bank.define(failure, &shapes)?;
        sorts.other_failure = *cons.last().ok_or(Fault::IllSorted)?;
        sorts.failures = named.into_iter().zip(cons).collect();
        Ok(sorts)
    }

    pub fn sort(&mut self, terms: &mut Terms, t: &LTy) -> Made<SortId> {
        let t = t.bare();
        if let Some(&s) = self.of.get(t) {
            return Ok(s);
        }
        let opaque = |terms: &mut Terms, n| terms.bank.sort(Sort::Opaque(n));
        let lir = self.lir;
        let sort = match t {
            LTy::Bool => Bank::BOOL,
            LTy::Int => Bank::INT,
            LTy::Text => self.text,
            LTy::Float => opaque(terms, FLOAT)?,
            LTy::Exact => opaque(terms, EXACT)?,
            LTy::Bytes => terms.bank.sort(Sort::Seq(Bank::INT))?,
            LTy::Data => opaque(terms, DATA)?,
            LTy::Never => self.of[&LTy::Unit],
            LTy::Func(..) | LTy::Event(_) | LTy::Reply(_) | LTy::Step(_) | LTy::World | LTy::Trace(_) => {
                opaque(terms, FOREIGN)?
            }
            LTy::Atomic(of) => return self.sort(terms, of),
            LTy::List(e) | LTy::Array(e, _) => {
                let e = self.sort(terms, e)?;
                terms.bank.sort(Sort::Seq(e))?
            }
            LTy::Set(e) => {
                let (e, unit) = (self.sort(terms, e)?, self.of[&LTy::Unit]);
                terms.bank.sort(Sort::Map(e, unit))?
            }
            LTy::Map(k, v) => {
                let (k, v) = (self.sort(terms, k)?, self.sort(terms, v)?);
                terms.bank.sort(Sort::Map(k, v))?
            }
            LTy::Option(x) => return self.data(terms, t, vec![vec![(**x).clone()], Vec::new()]),
            LTy::Outcome(x) => return self.data(terms, t, vec![vec![(**x).clone()], vec![LTy::Failure]]),
            LTy::Range(x) => return self.data(terms, t, vec![vec![(**x).clone(), (**x).clone(), LTy::Bool]]),
            LTy::Tuple(xs) => return self.data(terms, t, vec![xs.clone()]),
            LTy::Named(id) => {
                let of = |fields: &[spec_lang_lir::Field]| fields.iter().map(|f| f.ty.clone()).collect::<Vec<_>>();
                match &lir.ty(*id).def {
                    TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => opaque(terms, FOREIGN)?,
                    TypeDef::Record { fields } => return self.data(terms, t, vec![of(fields)]),
                    // Without a variant it has no value, and the kernel takes no such sort: one that has some says less.
                    TypeDef::Sum { variants } if variants.is_empty() => opaque(terms, FOREIGN)?,
                    TypeDef::Sum { variants } => {
                        return self.data(terms, t, variants.iter().map(|v| of(&v.fields)).collect());
                    }
                }
            }
            LTy::Unit
            | LTy::Failure
            | LTy::Time
            | LTy::Decimal { .. }
            | LTy::Word(_)
            | LTy::Id(_)
            | LTy::Date
            | LTy::Url
            | LTy::Token
            | LTy::Regex
            | LTy::Qty(..) => return Err(Fault::IllSorted),
        };
        self.of.insert(t.clone(), sort);
        Ok(sort)
    }

    /// A data sort with these constructors, declared before the sorts of its fields: they may hold it.
    fn data(&mut self, terms: &mut Terms, t: &LTy, cons: Vec<Vec<LTy>>) -> Made<SortId> {
        let sort = terms.bank.declare()?;
        self.of.insert(t.clone(), sort);
        let mut shapes = Vec::new();
        for fields in &cons {
            let of: Made<Vec<SortId>> = fields.iter().map(|f| self.sort(terms, f)).collect();
            shapes.push(of?);
        }
        let shapes: Vec<&[SortId]> = shapes.iter().map(Vec::as_slice).collect();
        let cons = terms.bank.define(sort, &shapes)?;
        self.cons.insert(sort, cons);
        Ok(sort)
    }

    /// The constructor of variant `tag`; a record, a tuple and a range have number 0 only.
    pub fn con(&mut self, terms: &mut Terms, t: &LTy, tag: u32) -> Made<ConId> {
        let sort = self.sort(terms, t)?;
        self.cons.get(&sort).and_then(|c| c.get(tag as usize)).copied().ok_or(Fault::IllSorted)
    }

    pub fn literal(&mut self, terms: &mut Terms, text: &str) -> Made {
        let n = self.texts.iter().position(|t| t == text).unwrap_or_else(|| {
            self.texts.push(text.to_string());
            self.texts.len() - 1
        });
        terms.bank.add(Op::Lit(u32::try_from(n).map_err(|_| Fault::TooMany)?, self.text), &[])
    }

    pub fn text_of(&self, literal: u32) -> Option<&str> {
        self.texts.get(literal as usize).map(String::as_str)
    }

    /// The failure `name` on data of these types.
    pub fn failure(&self, terms: &mut Terms, name: &str, types: &[LTy], data: &[TermId]) -> Made {
        let key = (name.to_string(), types.iter().map(|t| t.bare().clone()).collect());
        let con = self.failures.get(&key).copied().ok_or(Fault::Needs("an error the program names"))?;
        terms.con(con, data)
    }

    /// Every constructor of a failure `name`.
    pub fn failures_named(&self, name: &str) -> Vec<(ConId, &[LTy])> {
        self.failures.iter().filter(|((n, _), _)| n == name).map(|((_, ts), c)| (*c, ts.as_slice())).collect()
    }

    pub fn failure_of(&self, con: ConId) -> Option<(&str, &[LTy])> {
        self.failures.iter().find(|(_, c)| **c == con).map(|((n, ts), _)| (n.as_str(), ts.as_slice()))
    }
}

/// Every error the program can fail with, with the types of its data.
fn failures(lir: &Lir) -> Vec<(String, Vec<LTy>)> {
    let mut out: BTreeSet<(String, Vec<LTy>)> = BUILT_IN.iter().map(|n| (n.to_string(), Vec::new())).collect();
    let bare = |args: &[spec_lang_lir::node::Expr]| args.iter().map(|a| a.ty.bare().clone()).collect::<Vec<_>>();
    walk::program_exprs(lir, &mut |e| {
        if let ExprKind::Fail { name, args, .. } = &e.kind {
            out.insert((name.clone(), bare(args)));
        }
    });
    let guards = lir.rules.iter().flat_map(|r| &r.guards).chain(lir.fns.iter().flat_map(|f| &f.guards));
    out.extend(guards.map(|g| (g.error.name.clone(), bare(&g.error.args))));
    out.into_iter().collect()
}

/// The variants a type has a constructor for: a field list each.
pub fn is_sum(lir: &Lir, t: TypeId) -> bool {
    matches!(lir.ty(t).def, TypeDef::Sum { .. })
}
