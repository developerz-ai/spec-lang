//! What could be a law of a state: every guess of the forms there are, filled from the types. None of them was looked at
//! yet.
//!
//! | Of a step | Of a moment |
//! |---|---|
//! | a sum never changes, or by what an argument says | an entry here has one there, and that one is in such a way |
//! | a variant is never left, or only for one other | no two have the same |
//! | a number never falls, or never rises | a number is that of the entries, or above all of them |
//! | a field, an entry, a list never changes once it is there | one number is never more than another |
//! | a call touches no other entry than its own | two fields say the same |
//! | a rule never changes what it may write | an entry has its key in it |

use super::places::{Case, Measure, Names, Of, Place, article, unit};
use crate::story::words;
use spec_lang_ir::*;
use std::collections::{BTreeMap, BTreeSet};

/// So many numbers of a module are put together with each other.
const NUMBERS: usize = 8;

/// So many guesses about two fields that say the same.
const PAIRS: usize = 400;

/// The world or the values that a guess speaks of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Asks {
    /// Each step `s` of the rules that write one of these states, or of these rules alone.
    Steps { states: BTreeSet<StateId>, only: Option<Vec<RuleId>> },
    /// Each state `w`.
    States { states: BTreeSet<StateId> },
    /// Drawn values, by name and type; what is asked of them are these functions.
    Values { params: Vec<(String, String)>, of: Vec<FnId> },
}

impl Asks {
    /// The states or the functions that it speaks of.
    pub(super) fn of(&self) -> BTreeSet<DeclRef> {
        match self {
            Asks::Steps { states, .. } | Asks::States { states } => states.iter().map(|s| DeclRef::State(*s)).collect(),
            Asks::Values { of, .. } => of.iter().map(|f| DeclRef::Fn(*f)).collect(),
        }
    }
}

/// A claim that nobody has made yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Guess {
    pub(super) home: ModuleId,
    pub(super) asks: Asks,
    pub(super) name: String,
    pub(super) claim: String,
    /// Claims of the same form that have to be false somewhere, or the guess held for want of a question: the order
    /// matters to no function that says no of all that is drawn, and two numbers that are never 0 are 0 together.
    pub(super) never: Vec<String>,
    pub(super) says: String,
    /// Of two that catch the same, the lower is shown.
    pub(super) rank: u32,
    /// What several make together.
    pub(super) piece: Option<Piece>,
}

/// A guess that is one with others of its kind, where all of them hold for the same rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// The case of a place that is never left, by its number, and whether the entry may go.
    Final(Place, usize, bool),
    /// The field of an entry that never changes.
    Fixed(Place),
    /// Numbers that come to the same together.
    Sum(Vec<Measure>),
    /// The rule changes nothing, so no step of it does.
    Idle,
    /// So many entries are there at most: a drawn world has few, and says nothing about a limit above them.
    Count,
}

pub(super) struct Forms<'p> {
    names: Names<'p>,
    out: Vec<Guess>,
}

/// Every guess about the states of a module.
pub(super) fn of_states(names: Names<'_>, constants: &[(String, i128)]) -> Vec<Guess> {
    let mut forms = Forms { names, out: Vec::new() };
    let states = names.states();
    let shown = |s: &StateId| {
        let state = names.p.state(*s);
        names.p.labels_of(&state.info.labels, &state.ty).is_empty()
    };
    let states: Vec<StateId> = states.into_iter().filter(shown).collect();
    forms.sums(&states);
    for s in &states {
        for place in names.places(*s) {
            forms.cases(&place);
            forms.monotone(&place);
            forms.fixed(&place);
        }
        forms.kept(*s);
        forms.never_the_last(*s);
    }
    forms.calls(&states);
    forms.members(&states);
    forms.keys(&states);
    forms.unique(&states);
    forms.numbers(&states, constants);
    forms.agree(&states);
    forms.out
}

impl Forms<'_> {
    fn step(&mut self, states: &[StateId], rank: u32, name: String, says: String, claim: String) -> &mut Guess {
        let asks = Asks::Steps { states: states.iter().copied().collect(), only: None };
        self.push(asks, rank, name, says, claim)
    }

    fn state(&mut self, states: &[StateId], rank: u32, name: String, says: String, claim: String) -> &mut Guess {
        self.push(Asks::States { states: states.iter().copied().collect() }, rank, name, says, claim)
    }

    fn push(&mut self, asks: Asks, rank: u32, name: String, says: String, claim: String) -> &mut Guess {
        let home = self.names.home;
        self.out.push(Guess { home, asks, name, claim, never: Vec::new(), says, rank, piece: None });
        let last = self.out.len() - 1;
        &mut self.out[last]
    }

    // ---- of a step ----

    /// One number never changes, or two or three together.
    fn sums(&mut self, states: &[StateId]) {
        let n = self.names;
        let mut all: Vec<Measure> = states.iter().flat_map(|s| n.measures(*s)).collect();
        // What adds up amounts comes before how many there are.
        all.sort_by_key(|m| (m.how == ".size", !m.is_sum));
        all.truncate(NUMBERS);
        for (i, a) in all.iter().enumerate() {
            self.conserved(&[a]);
            for (j, b) in all.iter().enumerate().skip(i + 1).filter(|(_, b)| b.unit == a.unit) {
                self.conserved(&[a, b]);
                for c in all.iter().skip(j + 1).filter(|c| c.unit == a.unit) {
                    self.conserved(&[a, b, c]);
                }
            }
        }
    }

    fn conserved(&mut self, of: &[&Measure]) {
        let n = self.names;
        let sum = |w: &str| of.iter().map(|m| n.measured(m, w)).collect::<Vec<_>>().join(" + ");
        let states: Vec<StateId> = of.iter().map(|m| m.state).collect();
        let named =
            |m: &&Measure| if m.how == ".size" { format!("{}_size", ident(n, m.state)) } else { ident(n, m.state) };
        let name = of.iter().map(named).collect::<Vec<_>>().join("_and_");
        let words: Vec<String> = of.iter().map(|m| m.words.clone()).collect();
        let (name, says) = match of {
            [_] => (format!("{name}_is_conserved"), format!("{} never changes", words[0])),
            _ => {
                let all = crate::story::listed(&words);
                (format!("{name}_are_conserved"), format!("{all} always come to the same together"))
            }
        };
        let rank = 10 * u32::try_from(of.len()).unwrap_or(9);
        let guess = self.step(&states, rank, name, says, format!("{} == {}", sum("s.after"), sum("s.before")));
        guess.piece = Some(Piece::Sum(of.iter().map(|m| (*m).clone()).collect()));
    }

    /// A variant that is never left, or for one other alone.
    fn cases(&mut self, place: &Place) {
        let n = self.names;
        if !matches!(place.of, Of::One | Of::Each) {
            return;
        }
        let cases = n.cases(&place.ty);
        for (i, case) in cases.iter().enumerate() {
            // That nobody ever sets a flag is no end of anything.
            if cases.len() == 2 && i == 1 && matches!(open(n.p, &place.ty).0.as_ref(), Ty::Bool | Ty::Option(_)) {
                continue;
            }
            for may_go in [false, true] {
                if may_go && place.of == Of::One {
                    continue;
                }
                let guess = ended(n, place, &cases, &[i], may_go);
                self.out.push(guess);
            }
            if cases.len() < 3 {
                continue;
            }
            for (_, to) in cases.iter().enumerate().filter(|(j, _)| *j != i) {
                let (was, is) = (n.at(place, "s.before", "k"), n.at(place, "s.after", "k"));
                let there = if place.of == Of::Each {
                    format!("k in {} and ", n.state(place.state, "s.after"))
                } else {
                    String::new()
                };
                let claim = format!("{there}{} implies {} or {}", case.holds(&was), case.holds(&is), to.holds(&is));
                let claim = n.every(place, "s.before", "k", &claim);
                let name = format!("{}_only_becomes_{}", snake(&case.words), snake(&to.words));
                let says = format!("{} that is {} becomes {} and nothing else", n.words(place), case.words, to.words);
                self.step(&[place.state], 30, name, says, claim);
            }
        }
    }

    fn monotone(&mut self, place: &Place) {
        let n = self.names;
        if unit(n.p, &place.ty).is_none() || !matches!(place.of, Of::One | Of::Each) {
            return;
        }
        let (was, is) = (n.at(place, "s.before", "k"), n.at(place, "s.after", "k"));
        for (op, does) in [(">=", "falls"), ("<=", "rises")] {
            let claim = format!("{}{is} {op} {was}", self.while_there(place));
            let name = format!("{}_never_{does}", place_name(n, place));
            let says = format!("{} never {does}", n.words(place));
            self.step(&[place.state], 20, name, says, n.every(place, "s.before", "k", &claim));
        }
    }

    fn while_there(&self, place: &Place) -> String {
        if place.of == Of::Each {
            format!("k in {} implies ", self.names.state(place.state, "s.after"))
        } else {
            String::new()
        }
    }

    fn fixed(&mut self, place: &Place) {
        if place.of == Of::Each || place.of == Of::One && !place.path.is_empty() {
            self.out.push(unchanging(self.names, std::slice::from_ref(place)));
        }
    }

    /// Where one was in such a way one always is: among all, or among those with the same in their key.
    fn never_the_last(&mut self, s: StateId) {
        let n = self.names;
        let (places, many) = (n.places(s), n.many(s));
        for place in places.iter().filter(|p| p.of == Of::Each && p.path.len() < 2) {
            if matches!(open(n.p, &place.ty).0.as_ref(), Ty::Bool | Ty::Option(_)) {
                continue;
            }
            let groups = places.iter().filter(|p| p.of == Of::Key && p.path.len() == 1);
            for by in std::iter::once(None).chain(groups.map(Some)) {
                let alike = by.map(|by| format!("{} == {} and ", n.at(by, "s.after", "j"), n.at(by, "s.before", "k")));
                let whose = by.map(|by| format!(" with the same {}", words(&by.path[0]))).unwrap_or_default();
                for case in n.cases(&place.ty) {
                    let (was, is) = (n.at(place, "s.before", "k"), n.at(place, "s.after", "j"));
                    let still = format!("{}{}", alike.clone().unwrap_or_default(), case.holds(&is));
                    let after = n.state(s, "s.after");
                    let claim = format!("{} implies {after}.keys.any(j => {still})", case.holds(&was));
                    let of = by.map(|by| format!("_{}", snake(&by.path[0]))).unwrap_or_default();
                    let name = format!("a_{}{of}_stays", snake(&case.words));
                    let says = format!("where one of {many}{whose} is {}, one always is", case.words);
                    self.step(&[s], 14, name, says, n.every(place, "s.before", "k", &claim));
                }
            }
        }
    }

    /// Nothing is taken away.
    fn kept(&mut self, s: StateId) {
        let n = self.names;
        let (was, is) = (n.state(s, "s.before"), n.state(s, "s.after"));
        let (one, many) = (n.one(s), n.many(s));
        let gone = format!("no {one} is ever taken away");
        let (claim, says) = match n.ty(s) {
            Ty::Map(..) => (format!("{was}.keys.all(k => k in {is})"), gone),
            Ty::Set(_) => (format!("{was}.all(x => x in {is})"), gone),
            Ty::List(_) => (format!("{is}.take({was}.size) == {was}"), format!("{many} is only ever added to")),
            _ => return,
        };
        self.step(&[s], 25, format!("{}_are_kept", ident(n, s)), says, claim);
    }

    /// What the arguments of a call say of what it does.
    fn calls(&mut self, states: &[StateId]) {
        let n = self.names;
        let writes: BTreeMap<StateId, Vec<RuleId>> =
            states.iter().map(|s| (*s, laws::writers(n.p, &BTreeSet::from([*s])))).collect();
        for (s, rules) in &writes {
            let mut by_param: BTreeMap<Vec<String>, Vec<RuleId>> = BTreeMap::new();
            for r in rules {
                let rule = n.p.rule(*r);
                self.follows(*s, *r);
                self.idle(*s, *r);
                if let Ty::Map(key, _) = n.ty(*s) {
                    // A write to an entry that `@uses` names touches no other, and the language sees to it.
                    let is_said = rule.entries.iter().any(|e| e.state() == Some(*s));
                    let keys = rule.params.iter().filter(|x| x.ty == *key).map(|x| x.name.to_string());
                    let keys: Vec<String> = keys.collect();
                    if !is_said && !keys.is_empty() {
                        by_param.entry(keys).or_default().push(*r);
                    }
                }
            }
            for (keys, rules) in by_param {
                let (was, is) = (n.state(*s, "s.before"), n.state(*s, "s.after"));
                let own = keys.iter().map(|k| format!("k == s.event.{k}")).collect::<Vec<_>>().join(" or ");
                let claim = format!("({was}.keys + {is}.keys).all(k => {own} or {is}.get(k) == {was}.get(k))");
                let (one, names) = (n.one(*s), keys.iter().map(|k| words(k)).collect::<Vec<_>>());
                let says = format!("a call changes no other {one} than the one it names as {}", names.join(" or "));
                let guess = self.step(&[*s], 28, format!("other_{}_stay", ident(n, *s)), says, claim);
                guess.asks = Asks::Steps { states: BTreeSet::from([*s]), only: Some(rules) };
            }
        }
    }

    fn follows(&mut self, s: StateId, r: RuleId) {
        let n = self.names;
        let rule = n.p.rule(r);
        let named = words(&rule.info.name);
        for m in n.measures(s) {
            let (was, is) = (n.measured(&m, "s.before"), n.measured(&m, "s.after"));
            let mut by: Vec<(String, String, String)> = Vec::new();
            for x in rule.params.iter().filter(|x| unit(n.p, &x.ty).as_ref() == Some(&m.unit)) {
                let param = words(x.name.as_str());
                by.push((format!("s.event.{}", x.name), format!("its {param}"), x.name.to_string()));
            }
            if m.unit == Ty::Int && !m.is_sum {
                by.push(("1".into(), "one".into(), "one".into()));
            }
            for (amount, says, name) in by {
                for (op, does) in [("+", "adds"), ("-", "takes")] {
                    let where_to = if op == "+" { "to" } else { "from" };
                    let claim = format!("s.reply.is(Ok(_)) implies {is} == {was} {op} {amount}");
                    let says =
                        format!("`{}` {does} {says} {where_to} {} when it goes through", rule.info.name, m.words);
                    let name = format!("{}_{does}_{name}", snake(&named));
                    let guess = self.step(&[s], 22, name, says, claim);
                    guess.asks = Asks::Steps { states: BTreeSet::from([s]), only: Some(vec![r]) };
                }
            }
        }
    }

    fn idle(&mut self, s: StateId, r: RuleId) {
        let n = self.names;
        let (rule, many) = (words(&n.p.rule(r).info.name), n.many(s));
        let claim = format!("{} == {}", n.state(s, "s.after"), n.state(s, "s.before"));
        let name = format!("{}_leaves_{}", snake(&rule), ident(n, s));
        let says = format!("`{}` may write {many} and never changes anything in it", n.p.rule(r).info.name);
        let guess = self.step(&[s], 60, name, says, claim);
        guess.piece = Some(Piece::Idle);
        guess.asks = Asks::Steps { states: BTreeSet::from([s]), only: Some(vec![r]) };
    }

    // ---- of a moment ----

    /// What stands in one state is a key of another, and that entry is in such a way.
    fn members(&mut self, states: &[StateId]) {
        let n = self.names;
        let targets: Vec<(StateId, Ty)> = states
            .iter()
            .filter_map(|s| match n.ty(*s) {
                Ty::Map(k, _) | Ty::Set(k) => Some((*s, *k)),
                _ => None,
            })
            .collect();
        for s in states {
            for place in n.places(*s) {
                for (x, ty, when, says) in self.held(&place) {
                    if matches!(open(n.p, &ty).0.as_ref(), Ty::Bool | Ty::Unit) {
                        continue;
                    }
                    for (to, _) in targets.iter().filter(|(_, key)| *key == ty) {
                        let is_itself = *to == *s && place.path.is_empty() && matches!(place.of, Of::Key | Of::Item);
                        if is_itself {
                            continue;
                        }
                        self.member(&place, &x, &when, &says, *to);
                    }
                }
            }
        }
    }

    /// What a place holds: itself, and what is in its variants. How it is called, its type, what has to be so before
    /// there is one, and its words.
    fn held(&self, place: &Place) -> Vec<(String, Ty, String, String)> {
        let n = self.names;
        let at = n.at(place, "w", "k");
        let mut out = vec![(at.clone(), place.ty.clone(), String::new(), n.words(place))];
        for (pattern, ty, variant, _) in n.held(&place.ty) {
            let says = format!("what {} holds while it is {variant}", n.words(place));
            out.push(("x".into(), ty, format!("{at}.is({pattern}) implies "), says));
        }
        out
    }

    fn member(&mut self, place: &Place, x: &str, when: &str, says: &str, to: StateId) {
        let n = self.names;
        let (there, from) = (n.state(to, "w"), place_name(n, place));
        let claim = n.every(place, "w", "k", &format!("{when}{x} in {there}"));
        let name = format!("{from}_is_in_{}", ident(n, to));
        self.state(&[place.state, to], 32, name, format!("{says} is always one of {}", n.many(to)), claim);
        for entry in n.places(to).into_iter().filter(|e| e.of == Of::Each && e.path.len() < 2) {
            for case in n.cases(&entry.ty) {
                let holds = case.holds(&n.at(&entry, "w", x));
                let claim = n.every(place, "w", "k", &format!("{when}{x} in {there} and {holds}"));
                let name = format!("{from}_is_{}", snake(&case.words));
                let of = if entry.path.is_empty() {
                    String::new()
                } else {
                    format!("whose {} ", words(&entry.path.join(" ")))
                };
                let is = if of.is_empty() { "that is" } else { "is" };
                let says = format!("{says} is always one of {} {of}{is} {}", n.many(to), case.words);
                self.state(&[place.state, to], 34, name, says, claim);
            }
        }
    }

    /// Two states have an entry for the same keys, and an entry says itself under which key it is.
    fn keys(&mut self, states: &[StateId]) {
        let n = self.names;
        let keyed = |s: &StateId| match n.ty(*s) {
            Ty::Map(k, _) => Some((*s, *k, format!("{}.keys", n.state(*s, "w")))),
            Ty::Set(k) => Some((*s, *k, n.state(*s, "w"))),
            _ => None,
        };
        let all: Vec<(StateId, Ty, String)> = states.iter().filter_map(keyed).collect();
        for (i, (a, key, of_a)) in all.iter().enumerate() {
            for (b, _, of_b) in all.iter().skip(i + 1).filter(|(_, other, _)| other == key) {
                let name = format!("{}_as_{}", ident(n, *a), ident(n, *b));
                let says = format!("{} and {} always have the same keys", n.many(*a), n.many(*b));
                self.state(&[*a, *b], 23, name, says, format!("{of_a} == {of_b}"));
            }
            for place in n.places(*a).into_iter().filter(|p| p.of == Of::Each && !p.path.is_empty() && p.ty == *key) {
                let claim = n.every(&place, "w", "k", &format!("{} == k", n.at(&place, "w", "k")));
                let says = format!("{} is always the key that it is under", n.words(&place));
                self.state(&[*a], 23, format!("{}_is_its_key", place_name(n, &place)), says, claim);
            }
        }
    }

    fn unique(&mut self, states: &[StateId]) {
        let n = self.names;
        for place in states.iter().flat_map(|s| n.places(*s)).filter(|p| p.of == Of::Each) {
            let all = n.state(place.state, "w");
            let (a, b) = (n.at(&place, "w", "a"), n.at(&place, "w", "b"));
            let (many, field) = (n.many(place.state), words(&place.path.join(" ")));
            let pairs = |claim: String| format!("{all}.keys.all(a => {all}.keys.all(b => {claim}))");
            let field = if field.is_empty() { "value".to_string() } else { field };
            if matches!(place.ty, Ty::Named(..) | Ty::Id(_) | Ty::Text) {
                let says = format!("no two {many} have the same {field}");
                let name = format!("{}_is_unique", place_name(n, &place));
                self.state(&[place.state], 36, name, says, pairs(format!("a == b or {a} != {b}")));
            }
            for (pattern, _, variant, held) in n.held(&place.ty) {
                let claim = format!("a != b and {a}.is({pattern}) implies not {b}.is({pattern})");
                let says = format!("no two {many} are {variant} with the same {held}");
                self.state(&[place.state], 38, format!("one_{}_each", snake(&variant)), says, pairs(claim));
            }
        }
    }

    /// Numbers beside each other.
    fn numbers(&mut self, states: &[StateId], constants: &[(String, i128)]) {
        let n = self.names;
        let measures: Vec<Measure> = states.iter().flat_map(|s| n.measures(*s)).take(NUMBERS).collect();
        for (i, a) in measures.iter().enumerate() {
            for b in measures.iter().skip(i + 1).filter(|b| b.unit == a.unit) {
                let name = format!("{}_is_{}", measure_name(n, a), measure_name(n, b));
                let claim = format!("{} == {}", n.measured(a, "w"), n.measured(b, "w"));
                self.state(&[a.state, b.state], 24, name, format!("{} is always {}", a.words, b.words), claim);
            }
            if a.unit != Ty::Int {
                continue;
            }
            for (c, _) in constants {
                let name = format!("{}_at_most_{}", measure_name(n, a), snake(c));
                let says = format!("{} is never more than {c}", a.words);
                self.state(&[a.state], 40, name, says, format!("{} <= {c}", n.measured(a, "w")));
            }
        }
        let places: Vec<Place> = states.iter().flat_map(|s| n.places(*s)).collect();
        let numbers: Vec<&Place> = places.iter().filter(|p| unit(n.p, &p.ty).is_some()).collect();
        for x in numbers.iter().filter(|p| p.of != Of::Key) {
            let Some(zero) = unit(n.p, &x.ty).and_then(|unit| n.zero(&unit)) else { continue };
            let claim = n.every(x, "w", "k", &format!("{} >= {zero}", n.at(x, "w", "k")));
            let says = format!("{} is never below {zero}", n.words(x));
            self.state(&[x.state], 21, format!("{}_never_below_0", place_name(n, x)), says, claim);
        }
        for top in numbers.iter().filter(|p| p.of == Of::One) {
            for x in numbers.iter().filter(|p| p.of != Of::One && unit(n.p, &p.ty) == unit(n.p, &top.ty)) {
                for (op, says) in [("<", "below"), ("<=", "at most")] {
                    let claim = format!("{} {op} {}", n.at(x, "w", "k"), n.at(top, "w", "k"));
                    let name = format!("{}_below_{}", place_name(n, x), place_name(n, top));
                    let says = format!("{} is always {says} {}", n.words(x), n.words(top));
                    self.state(&[x.state, top.state], 35, name, says, n.every(x, "w", "k", &claim));
                }
            }
        }
        for a in &numbers {
            for b in numbers.iter().filter(|b| beside(a, b) && unit(n.p, &a.ty) == unit(n.p, &b.ty)) {
                let claim = format!("{} <= {}", n.at(a, "w", "k"), n.at(b, "w", "k"));
                let name = format!("{}_at_most_{}", place_name(n, a), snake(&words(&place_name(n, b))));
                let says = format!("{} is never more than {}", n.words(a), n.words(b));
                self.state(&[a.state, b.state], 35, name, says, n.every(a, "w", "k", &claim));
            }
        }
        self.groups(&places, constants);
    }

    /// How many entries have the same in a field: no more than a constant, or than a number of what they have in common.
    fn groups(&mut self, places: &[Place], constants: &[(String, i128)]) {
        let n = self.names;
        for by in places.iter().filter(|p| !p.path.is_empty() && matches!(p.of, Of::Key | Of::Each | Of::Item)) {
            let (all, one) = (n.state(by.state, "w"), by.path.iter().map(|f| format!(".{f}")).collect::<String>());
            let many = match by.of {
                Of::Key => format!("{all}.keys"),
                Of::Each => format!("{all}.values"),
                _ => all,
            };
            let (what, field) = (n.many(by.state), words(&by.path.join(" ")));
            for (c, _) in constants {
                let claim = format!("{many}.all(x => {many}.filter(it{one} == x{one}).size <= {c})");
                let says = format!("there are never more than {c} {what} with the same {field}");
                let name = format!("{}_at_most_{}", place_name(n, by), snake(c));
                self.state(&[by.state], 42, name, says, claim).piece = Some(Piece::Count);
            }
            let limits =
                places.iter().filter(|p| p.of == Of::Each && !p.path.is_empty() && unit(n.p, &p.ty) == Some(Ty::Int));
            for limit in limits.filter(|p| matches!(n.ty(p.state), Ty::Map(k, _) if *k == by.ty)) {
                let to = n.state(limit.state, "w");
                let claim =
                    format!("{to}.keys.all(k => {many}.filter(it{one} == k).size <= {})", n.at(limit, "w", "k"));
                let says = format!("there are never more {what} with one {field} than {} says", n.words(limit));
                let name = format!("{}_within_{}", ident(n, by.state), place_name(n, limit));
                self.state(&[by.state, limit.state], 33, name, says, claim).piece = Some(Piece::Count);
            }
        }
    }

    /// Two places say the same: one is in such a way when the other is.
    fn agree(&mut self, states: &[StateId]) {
        let n = self.names;
        let places: Vec<Place> = states.iter().flat_map(|s| n.places(*s)).filter(|p| p.path.len() < 2).collect();
        let ways = |p: &Place| -> Vec<(String, String)> {
            let at = n.at(p, "w", "k");
            let cases = n.cases(&p.ty).into_iter().map(|c: Case| (c.holds(&at), c.words));
            let zero = (unit(n.p, &p.ty) == Some(Ty::Int)).then(|| (format!("{at} == 0"), "0".to_string()));
            cases.chain(zero).collect()
        };
        let mut left = PAIRS;
        for (i, a) in places.iter().enumerate() {
            for b in places.iter().skip(i + 1).filter(|b| beside(a, b)) {
                for (x, of_x) in ways(a) {
                    for (y, of_y) in ways(b) {
                        let names = [
                            format!("{}_{}", place_name(n, a), snake(&of_x)),
                            format!("{}_{}", place_name(n, b), snake(&of_y)),
                        ];
                        let says = [format!("{} is {of_x}", n.words(a)), format!("{} is {of_y}", n.words(b))];
                        let all = [
                            (31, format!("({x}) == ({y})"), format!("{} exactly when {}", says[0], says[1]), "means"),
                            (39, format!("{x} implies {y}"), format!("while {}, {}", says[0], says[1]), "needs"),
                            (39, format!("{y} implies {x}"), format!("while {}, {}", says[1], says[0]), "is_needed_by"),
                        ];
                        for (rank, claim, says, how) in all {
                            if left == 0 {
                                return;
                            }
                            left -= 1;
                            let name = format!("{}_{how}_{}", names[0], names[1]);
                            let guess = self.state(&[a.state, b.state], rank, name, says, n.every(a, "w", "k", &claim));
                            if how == "means" {
                                let never = [format!("not ({x})"), x.clone()];
                                guess.never = never.iter().map(|never| n.every(a, "w", "k", never)).collect();
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Whether one name reaches both: two fields of one entry, or two things that are there once.
fn beside(a: &Place, b: &Place) -> bool {
    a != b
        && a.of == b.of
        && (a.of == Of::One || a.state == b.state)
        && !a.path.starts_with(&b.path[..])
        && !b.path.starts_with(&a.path[..])
        || a.of == Of::One && b.of == Of::One && a.state != b.state
}

/// A place in one of `which` of its cases stays as it is.
fn ended(n: Names<'_>, place: &Place, cases: &[Case], which: &[usize], may_go: bool) -> Guess {
    let (was, is) = (n.at(place, "s.before", "k"), n.at(place, "s.after", "k"));
    let of: Vec<&Case> = which.iter().filter_map(|i| cases.get(*i)).collect();
    let others: Vec<&Case> = cases.iter().filter(|c| !of.contains(c)).collect();
    let premise = match (&of[..], &others[..]) {
        ([one], _) => one.holds(&was),
        (_, [other]) if other.value().is_some() => format!("{was} != {}", other.value().unwrap_or_default()),
        (many, _) => match many.iter().map(|c| c.value()).collect::<Option<Vec<_>>>() {
            Some(values) => format!("{was} in [{}]", values.join(", ")),
            None => format!("({})", many.iter().map(|c| c.holds(&was)).collect::<Vec<_>>().join(" or ")),
        },
    };
    let (before, after) = (n.state(place.state, "s.before"), n.state(place.state, "s.after"));
    let claim = match (place.of, may_go) {
        (Of::Each, false) if place.path.is_empty() => format!("{premise} implies {after}.get(k) == {before}.get(k)"),
        (Of::Each, false) => format!("{premise} implies k in {after} and {is} == {was}"),
        (Of::Each, true) => format!("k in {after} and {premise} implies {is} == {was}"),
        _ => format!("{premise} implies {is} == {was}"),
    };
    let named: Vec<String> = of.iter().map(|c| c.words.clone()).collect();
    let how = if may_go { "stays so for as long as it is there" } else { "stays as it is for ever" };
    Guess {
        home: n.home,
        asks: Asks::Steps { states: BTreeSet::from([place.state]), only: None },
        name: format!("{}_is_final", snake(&named.join("_or_"))),
        claim: n.every(place, "s.before", "k", &claim),
        says: format!("{} that is {} {how}", n.words(place), named.join(" or ")),
        rank: 12 + u32::from(may_go),
        never: Vec::new(),
        piece: Some(Piece::Final(place.clone(), which[0], may_go)),
    }
}

/// These fields of the entries of one state never change while the entry is there.
fn unchanging(n: Names<'_>, places: &[Place]) -> Guess {
    let first = &places[0];
    let same = |p: &Place| format!("{} == {}", n.at(p, "s.after", "k"), n.at(p, "s.before", "k"));
    let all = places.iter().map(same).collect::<Vec<_>>().join(" and ");
    let (claim, whose) = match first.of {
        Of::Each => (format!("k in {} implies {all}", n.state(first.state, "s.after")), n.one(first.state)),
        _ => (all, n.many(first.state)),
    };
    let fields: Vec<String> = places.iter().map(|p| words(&p.path.join(" "))).filter(|f| !f.is_empty()).collect();
    let (says, name) = if fields.is_empty() {
        (
            format!("{} {whose} never changes once it is there", article(&whose)),
            format!("{}_never_change", ident(n, first.state)),
        )
    } else {
        let of = if first.of == Of::Each { format!("{} {whose}", article(&whose)) } else { whose };
        let never = if fields.len() == 1 { "never changes" } else { "never change" };
        let named = snake(&fields.join("_and_"));
        (format!("the {} of {of} {never}", crate::story::listed(&fields)), format!("{named}_{}", snake(never)))
    };
    Guess {
        home: n.home,
        asks: Asks::Steps { states: BTreeSet::from([first.state]), only: None },
        name,
        claim: n.every(first, "s.before", "k", &claim),
        says,
        rank: 19,
        never: Vec::new(),
        piece: Some(Piece::Fixed(first.clone())),
    }
}

/// What those of `held` that hold for the same rules say together: several variants that are final, several fields that
/// never change.
pub(super) fn joined(p: &Program, held: &[(&Guess, &BTreeSet<RuleId>)]) -> Vec<(Guess, BTreeSet<RuleId>)> {
    let mut out = Vec::new();
    for (i, (guess, rules)) in held.iter().enumerate() {
        let n = Names { p, home: guess.home };
        let alike = held.iter().enumerate().filter(|(_, (_, of))| of == rules);
        match &guess.piece {
            Some(Piece::Final(place, _, may_go)) => {
                let which: Vec<(usize, usize)> = alike
                    .filter_map(|(at, (g, _))| match &g.piece {
                        Some(Piece::Final(other, case, go)) if other == place && go == may_go => Some((at, *case)),
                        _ => None,
                    })
                    .collect();
                let cases: Vec<usize> = which.iter().map(|(_, case)| *case).collect();
                let all = n.cases(&place.ty);
                if which.first().is_some_and(|(at, _)| *at == i) && (2..all.len()).contains(&cases.len()) {
                    out.push((
                        Guess { piece: None, rank: 11, ..ended(n, place, &all, &cases, *may_go) },
                        (*rules).clone(),
                    ));
                }
            }
            Some(Piece::Fixed(place)) if !place.path.is_empty() => {
                let which: Vec<(usize, Place)> = alike
                    .filter_map(|(at, (g, _))| match &g.piece {
                        Some(Piece::Fixed(x)) if (x.state, x.of) == (place.state, place.of) && !x.path.is_empty() => {
                            Some((at, x.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                let places: Vec<Place> = which.iter().map(|(_, x)| x.clone()).collect();
                // A field of a field that never changes is part of it.
                let is_part = |x: &Place| places.iter().any(|y| y != x && x.path.starts_with(&y.path));
                let whole: Vec<Place> = places.iter().filter(|x| !is_part(x)).cloned().collect();
                if which.first().is_some_and(|(at, _)| *at == i) && whole.len() > 1 {
                    out.push((Guess { piece: None, rank: 18, ..unchanging(n, &whole) }, (*rules).clone()));
                }
            }
            _ => {}
        }
    }
    out
}

pub(super) fn snake(words: &str) -> String {
    let clean: String = words.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    clean.split('_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_")
}

fn ident(n: Names<'_>, s: StateId) -> String {
    snake(&n.many(s))
}

fn place_name(n: Names<'_>, p: &Place) -> String {
    snake(&[&[n.many(p.state)], &p.path[..]].concat().join("_"))
}

fn measure_name(n: Names<'_>, m: &Measure) -> String {
    let fields: String = m.how.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '.').collect();
    let last = fields.rsplit('.').next().unwrap_or_default().trim_start_matches("sumit").to_string();
    snake(&format!("{}_{last}", n.many(m.state)))
}
