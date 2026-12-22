//! Classes of equal terms, kept as facts come, with the facts that made any two equal.
//!
//! What it finds is what `proof/src/closure.rs` finds: the same rules, applied where something changed and not in rounds
//! over everything. Nothing here is trusted. [`Graph::why`] names a few facts, and the kernel works the equality out of
//! those again.

use spec_lang_proof::{Bank, Fault, Op, TermId};
use std::collections::{BTreeMap, BTreeSet};

/// A fact, by a number of its own: its place among the facts of a branch changes from proof to certificate.
pub type Name = u32;

type Node = u32;

#[derive(Clone, Debug)]
enum Reason {
    Fact(Name),
    /// One operator on arguments that are equal, pair by pair.
    Alike,
    /// These pairs are equal, and the operator says the rest.
    Since(Vec<(Node, Node)>),
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    terms: Vec<TermId>,
    nodes: BTreeMap<TermId, Node>,
    /// The operator, with the body of a binder, as a number.
    ops: BTreeMap<(Op, Option<TermId>), u32>,
    op: Vec<u32>,
    args: Vec<Vec<Node>>,
    root: Vec<Node>,
    members: Vec<Vec<Node>>,
    uses: Vec<Vec<Node>>,
    /// Towards the root of a tree over each class, with the reason of the step.
    next: Vec<Option<(Node, Reason)>>,
    /// Of a class: a member that is a constant or a constructor on its fields.
    built: Vec<Option<Node>>,
    alike: BTreeMap<(u32, Vec<Node>), Node>,
    waiting: Vec<(Node, Node, Reason)>,
    conflict: Option<(Node, Node)>,
}

const TRUE: Node = 0;
const FALSE: Node = 1;

impl Graph {
    pub fn new(bank: &Bank) -> Result<Graph, Fault> {
        let mut g = Graph::default();
        g.add(bank, Bank::TRUE)?;
        g.add(bank, Bank::FALSE)?;
        Ok(g)
    }

    pub fn terms(&self) -> &[TermId] {
        &self.terms
    }

    /// Takes in a term with its parts, not those inside a binder.
    pub fn add(&mut self, bank: &Bank, t: TermId) -> Result<Node, Fault> {
        if let Some(&n) = self.nodes.get(&t) {
            return Ok(n);
        }
        let mut work = vec![t];
        while let Some(&t) = work.last() {
            if self.nodes.contains_key(&t) {
                work.pop();
                continue;
            }
            let term = bank.term(t)?;
            let (body, free) = match (&term.op, term.args.split_last()) {
                (Op::Forall(_) | Op::Exists(_) | Op::Agg, Some((&body, free))) => (Some(body), free),
                _ => (None, &term.args[..]),
            };
            let mut args = Vec::with_capacity(free.len());
            for a in free {
                match self.nodes.get(a) {
                    Some(&n) => args.push(n),
                    None => work.push(*a),
                }
            }
            if args.len() == free.len() {
                work.pop();
                let built = matches!(term.op, Op::True | Op::False | Op::Int(_) | Op::Lit(..) | Op::Con(_));
                self.enter(bank, t, (term.op.clone(), body), args, built)?;
            }
        }
        Ok(self.nodes[&t])
    }

    fn enter(
        &mut self,
        bank: &Bank,
        t: TermId,
        op: (Op, Option<TermId>),
        args: Vec<Node>,
        built: bool,
    ) -> Result<(), Fault> {
        let n = u32::try_from(self.terms.len()).map_err(|_| Fault::TooMany)?;
        let ops = u32::try_from(self.ops.len()).map_err(|_| Fault::TooMany)?;
        let op = *self.ops.entry(op).or_insert(ops);
        self.terms.push(t);
        self.nodes.insert(t, n);
        self.op.push(op);
        self.root.push(n);
        self.members.push(vec![n]);
        self.uses.push(Vec::new());
        self.next.push(None);
        self.built.push(built.then_some(n));
        for &a in &args {
            let class = self.root[a as usize];
            self.uses[class as usize].push(n);
        }
        self.args.push(args);
        self.sign(n);
        self.evaluate(bank, n)?;
        self.settle(bank)
    }

    /// Finds the other term that is this operator on equal arguments.
    fn sign(&mut self, n: Node) {
        let key = (self.op[n as usize], self.args[n as usize].iter().map(|&a| self.root[a as usize]).collect());
        match self.alike.get(&key) {
            Some(&other) if self.root[other as usize] != self.root[n as usize] => {
                self.waiting.push((n, other, Reason::Alike));
            }
            Some(_) => {}
            None => _ = self.alike.insert(key, n),
        }
    }

    /// `t` is a fact, called `name`.
    pub fn assume(&mut self, bank: &Bank, t: TermId, name: Name) -> Result<(), Fault> {
        let n = self.add(bank, t)?;
        self.waiting.push((n, TRUE, Reason::Fact(name)));
        self.settle(bank)
    }

    pub fn conflict(&self) -> bool {
        self.conflict.is_some()
    }

    pub fn class(&self, t: TermId) -> Option<u32> {
        self.nodes.get(&t).map(|&n| self.root[n as usize])
    }

    pub fn same(&self, a: TermId, b: TermId) -> bool {
        a == b || matches!((self.class(a), self.class(b)), (Some(x), Some(y)) if x == y)
    }

    /// Whether a truth is settled.
    pub fn truth(&self, t: TermId) -> Option<bool> {
        let class = self.class(t)?;
        if class == self.root[TRUE as usize] {
            Some(true)
        } else if class == self.root[FALSE as usize] {
            Some(false)
        } else {
            None
        }
    }

    /// The terms equal to `t`, in the order they were made known.
    pub fn equals(&self, t: TermId) -> Vec<TermId> {
        let Some(class) = self.class(t) else { return vec![t] };
        let mut all: Vec<Node> = self.members[class as usize].clone();
        all.sort_unstable();
        all.into_iter().map(|n| self.terms[n as usize]).collect()
    }

    /// The constant or the constructor on its fields that `t` is equal to.
    pub fn built(&self, t: TermId) -> Option<TermId> {
        let class = self.class(t)?;
        self.built[class as usize].map(|n| self.terms[n as usize])
    }

    fn settle(&mut self, bank: &Bank) -> Result<(), Fault> {
        while let Some((a, b, why)) = self.waiting.pop() {
            if self.conflict.is_some() {
                self.waiting.clear();
                break;
            }
            self.join(bank, a, b, why)?;
        }
        Ok(())
    }

    fn join(&mut self, bank: &Bank, a: Node, b: Node, why: Reason) -> Result<(), Fault> {
        let (ra, rb) = (self.root[a as usize], self.root[b as usize]);
        if ra == rb {
            return Ok(());
        }
        // The smaller class goes into the larger.
        let (a, b, ra, rb) = if self.members[ra as usize].len() <= self.members[rb as usize].len() {
            (a, b, ra, rb)
        } else {
            (b, a, rb, ra)
        };
        self.turn(a);
        self.next[a as usize] = Some((b, why));
        let moved = std::mem::take(&mut self.members[ra as usize]);
        for &m in &moved {
            self.root[m as usize] = rb;
        }
        let used = std::mem::take(&mut self.uses[ra as usize]);
        let (own, other) = (self.built[ra as usize], self.built[rb as usize]);
        match (own, other) {
            (Some(x), Some(y)) => {
                let pairs = vec![(x, y)];
                if self.op[x as usize] != self.op[y as usize] {
                    self.conflict = Some((x, y));
                } else {
                    let (xs, ys) = (self.args[x as usize].clone(), self.args[y as usize].clone());
                    for (p, q) in xs.into_iter().zip(ys) {
                        self.waiting.push((p, q, Reason::Since(pairs.clone())));
                    }
                }
            }
            (Some(x), None) => self.built[rb as usize] = Some(x),
            (None, _) => {}
        }
        // What is new to one side is looked at again.
        let mut again: BTreeSet<Node> = used.iter().copied().collect();
        if own.is_some() != other.is_some() {
            let gained =
                if own.is_some() { (&self.members[rb as usize], &self.uses[rb as usize]) } else { (&moved, &used) };
            again.extend(gained.0);
            again.extend(gained.1);
        }
        self.members[rb as usize].extend(moved);
        for &u in &used {
            self.sign(u);
        }
        self.uses[rb as usize].extend(used);
        for n in again {
            self.evaluate(bank, n)?;
        }
        Ok(())
    }

    /// Makes `n` the root of its tree.
    fn turn(&mut self, n: Node) {
        let mut at = n;
        let mut before: Option<(Node, Reason)> = None;
        loop {
            let after = std::mem::replace(&mut self.next[at as usize], before);
            let Some((up, why)) = after else { return };
            before = Some((at, why));
            at = up;
        }
    }

    fn is(&self, a: Node, b: Node) -> bool {
        self.root[a as usize] == self.root[b as usize]
    }

    fn since(&mut self, a: Node, b: Node, pairs: Vec<(Node, Node)>) {
        if !self.is(a, b) {
            self.waiting.push((a, b, Reason::Since(pairs)));
        }
    }

    /// What an operator says of the term by its arguments, and of those by the term.
    fn evaluate(&mut self, bank: &Bank, n: Node) -> Result<(), Fault> {
        let term = bank.term(self.terms[n as usize])?;
        let args = self.args[n as usize].clone();
        match (&term.op, &args[..]) {
            (Op::Eq, &[a, b]) => {
                if self.is(a, b) {
                    self.since(n, TRUE, vec![(a, b)]);
                } else if self.is(n, TRUE) {
                    self.since(a, b, vec![(n, TRUE)]);
                } else if let (Some(x), Some(y)) =
                    (self.built[self.root[a as usize] as usize], self.built[self.root[b as usize] as usize])
                    && self.op[x as usize] != self.op[y as usize]
                {
                    self.since(n, FALSE, vec![(a, x), (b, y)]);
                }
            }
            (Op::Not, &[a]) => {
                for (this, that) in [(TRUE, FALSE), (FALSE, TRUE)] {
                    if self.is(a, this) {
                        self.since(n, that, vec![(a, this)]);
                    }
                    if self.is(n, this) {
                        self.since(a, that, vec![(n, this)]);
                    }
                }
            }
            (Op::And, all) => self.connective(n, all, TRUE, FALSE),
            (Op::Or, all) => self.connective(n, all, FALSE, TRUE),
            (Op::Ite, &[c, a, b]) => {
                if self.is(c, TRUE) {
                    self.since(n, a, vec![(c, TRUE)]);
                } else if self.is(c, FALSE) {
                    self.since(n, b, vec![(c, FALSE)]);
                }
            }
            (Op::Sel(c, i), &[a]) => {
                if let Some(x) = self.built[self.root[a as usize] as usize]
                    && bank.term(self.terms[x as usize])?.op == Op::Con(*c)
                    && let Some(&field) = self.args[x as usize].get(*i as usize)
                {
                    self.since(n, field, vec![(a, x)]);
                }
            }
            (Op::Is(c), &[a]) => {
                if let Some(x) = self.built[self.root[a as usize] as usize]
                    && let Op::Con(d) = bank.term(self.terms[x as usize])?.op
                {
                    self.since(n, if *c == d { TRUE } else { FALSE }, vec![(a, x)]);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn connective(&mut self, n: Node, all: &[Node], unit: Node, zero: Node) {
        if let Some(&a) = all.iter().find(|&&a| self.is(a, zero)) {
            return self.since(n, zero, vec![(a, zero)]);
        }
        let open: Vec<Node> = all.iter().copied().filter(|&a| !self.is(a, unit)).collect();
        let units = |g: &Graph| all.iter().copied().filter(|&a| g.is(a, unit)).map(|a| (a, unit)).collect::<Vec<_>>();
        match open[..] {
            [] => self.since(n, unit, units(self)),
            [last] => self.since(n, last, units(self)),
            _ if self.is(n, unit) => {
                for a in open {
                    self.since(a, unit, vec![(n, unit)]);
                }
            }
            _ => {}
        }
    }

    /// The facts that make two terms of one class equal.
    pub fn why(&self, a: TermId, b: TermId) -> BTreeSet<Name> {
        match (self.nodes.get(&a), self.nodes.get(&b)) {
            (Some(&a), Some(&b)) => self.explain(vec![(a, b)]),
            _ => BTreeSet::new(),
        }
    }

    /// The facts that cannot all be true.
    pub fn why_conflict(&self) -> BTreeSet<Name> {
        self.conflict.map(|pair| self.explain(vec![pair])).unwrap_or_default()
    }

    fn explain(&self, mut work: Vec<(Node, Node)>) -> BTreeSet<Name> {
        let mut out = BTreeSet::new();
        let mut done = BTreeSet::new();
        while let Some((a, b)) = work.pop() {
            if a == b || !done.insert((a.min(b), a.max(b))) {
                continue;
            }
            // Up from `a`, then from `b` to the first that was passed.
            let mut passed = BTreeSet::new();
            let mut at = Some(a);
            while let Some(n) = at {
                passed.insert(n);
                at = self.next[n as usize].as_ref().map(|(up, _)| *up);
            }
            let mut meet = b;
            while !passed.contains(&meet) {
                match &self.next[meet as usize] {
                    Some((up, _)) => meet = *up,
                    None => return out, // of two classes: nothing makes them equal
                }
            }
            for start in [a, b] {
                let mut at = start;
                while at != meet {
                    let Some((up, why)) = &self.next[at as usize] else { break };
                    match why {
                        Reason::Fact(name) => _ = out.insert(*name),
                        Reason::Since(pairs) => work.extend(pairs),
                        Reason::Alike => {
                            work.extend(
                                self.args[at as usize].iter().copied().zip(self.args[*up as usize].iter().copied()),
                            );
                        }
                    }
                    at = *up;
                }
            }
        }
        out
    }
}
