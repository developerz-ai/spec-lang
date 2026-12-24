//! What could be a law of a function that reads no state: what its answer has to do with what it was given, and with what
//! another function gives.

use super::forms::{Asks, Guess, snake};
use super::places::{Names, unit};
use crate::story::words;
use spec_lang_ident::Index;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::cell::Cell;

/// A function that a law can ask: its answer hangs on its arguments alone, and all of them can be drawn.
#[derive(Clone, Debug)]
struct Asked {
    id: FnId,
    /// As the home module calls it.
    name: String,
    params: Vec<(String, Ty)>,
    /// What a `@pre` asks of a parameter, of `self` as a `where` says it.
    under: Vec<(String, String)>,
    gives: Ty,
}

impl Asked {
    /// The call with these arguments: `add(a, b: b)`.
    fn call(&self, args: &[String]) -> String {
        let given = self.params.iter().zip(args).enumerate();
        let given = given.map(|(i, ((name, _), v))| if i == 0 { v.clone() } else { format!("{name}: {v}") });
        format!("{}({})", self.name, given.collect::<Vec<_>>().join(", "))
    }

    /// Each argument by its own name, but for those that `other` says.
    fn with(&self, other: &[(usize, &str)]) -> String {
        let of = |(i, (name, _)): (usize, &(String, Ty))| {
            other.iter().find(|(at, _)| *at == i).map_or_else(|| name.clone(), |(_, v)| (*v).to_string())
        };
        self.call(&self.params.iter().enumerate().map(of).collect::<Vec<_>>())
    }

    /// The only argument.
    fn of(&self, x: &str) -> String {
        format!("{}({x})", self.name)
    }
}

/// What is claimed of drawn values, and what has to be so of some of them for that to say anything.
struct Claim {
    text: String,
    needs: Vec<String>,
}

impl Claim {
    fn plain(text: String) -> Claim {
        Claim { text, needs: Vec::new() }
    }
}

struct Forms<'p> {
    names: Names<'p>,
    out: Vec<Guess>,
}

/// Every guess about the functions of a module, `among` which it asks.
pub(super) fn of_functions(names: Names<'_>, index: &Index, among: &dyn Fn(FnId) -> bool) -> Vec<Guess> {
    let (p, home) = (names.p, names.home);
    let all: Vec<Asked> = (0..).map(FnId).zip(&p.fns).filter_map(|(id, _)| asked(names, index, id)).collect();
    let mut forms = Forms { names, out: Vec::new() };
    for f in all.iter().filter(|f| p.func(f.id).info.module == home && among(f.id)) {
        forms.again(f);
        forms.turned(f);
        forms.of_a_list(f, &all);
        forms.beside_its_arguments(f);
        all.iter().filter(|g| g.id != f.id).for_each(|g| forms.back(f, g));
    }
    forms.out
}

fn asked(n: Names<'_>, index: &Index, id: FnId) -> Option<Asked> {
    let (p, f) = (n.p, n.p.func(id));
    let is_plain = f.generics.is_empty()
        && !f.params.is_empty()
        && !f.info.name.contains('.')
        && !p.is_part(DeclRef::Fn(id))
        && matches!(f.body, Body::Define(_))
        && f.params
            .iter()
            .all(|x| x.mode == Mode::Val && x.default.is_none() && p.labels_of(&x.labels, &x.ty).is_empty());
    let name = p.name_in(n.home, DeclRef::Fn(id)).filter(|_| is_plain && p.module(f.info.module).library.is_none())?;
    let leans =
        |e: &&spec_lang_ident::DeclEntry| matches!(e.r, DeclRef::State(_) | DeclRef::Rule(_) | DeclRef::Handler(_));
    if index.reached(&[DeclRef::Fn(id)]).iter().any(leans) || !f.uses.is_empty() {
        return None;
    }
    let gives = f.result.clone()?;
    let params = f.params.iter().map(|x| (x.name.to_string(), x.ty.clone())).collect::<Vec<_>>();
    let is_drawn = params.iter().map(|(_, ty)| ty).chain([&gives]).all(|ty| !ty.holds_function() && *ty != Ty::Unit);
    // The words of another module may be none here.
    let under = if f.info.module == n.home { under(p, f) } else { Vec::new() };
    is_drawn.then_some(Asked { id, name, params, under, gives })
}

/// Each `@pre` that speaks of one parameter alone, with that parameter's name.
fn under(p: &Program, f: &FnDecl) -> Vec<(String, String)> {
    let of = |asks: &Contract| {
        let mut places: Vec<(&str, Span)> = Vec::new();
        walk_expr(p, &asks.cond, &mut |e| {
            if let ExprKind::Local(x) = &e.kind
                && f.params.iter().any(|param| param.name == *x)
            {
                places.push((x, e.span));
            }
        });
        let (name, _) = *places.first()?;
        if places.iter().any(|(x, _)| *x != name) {
            return None;
        }
        places.sort_by_key(|(_, at)| at.lo);
        let (mut text, mut from) = (String::new(), asks.cond.span.lo);
        for (_, at) in &places {
            text += p.snippet(Span::new(at.file, from, at.lo));
            text += "self";
            from = at.hi;
        }
        text += p.snippet(Span::new(asks.cond.span.file, from, asks.cond.span.hi));
        Some((name.to_string(), text))
    };
    f.pre.iter().filter_map(of).collect()
}

impl Forms<'_> {
    /// `params` by name and type. A type that the home module has no name for is no parameter of a law there.
    fn push(
        &mut self,
        rank: u32,
        of: &[&Asked],
        name: String,
        params: Vec<(String, &Ty)>,
        says: String,
        Claim { text: claim, needs }: Claim,
    ) {
        let under = |x: &str| -> Vec<&str> {
            let all = of.iter().flat_map(|f| &f.under);
            all.filter(|(name, _)| name == x).map(|(_, asks)| asks.as_str()).collect()
        };
        let written = |(x, ty): (String, &Ty)| {
            let ty = self.written(ty)?;
            let asks = under(&x);
            let ty = if asks.is_empty() { ty } else { format!("{ty} where {}", asks.join(" and ")) };
            Some((x, ty))
        };
        let written = params.into_iter().map(written).collect::<Option<Vec<_>>>();
        let Some(params) = written else { return };
        let asks = Asks::Values { params, of: of.iter().map(|f| f.id).collect() };
        let never = needs.iter().map(|need| format!("not ({need})")).collect();
        self.out.push(Guess { home: self.names.home, asks, name, claim, never, says, rank, piece: None });
    }

    /// Where `they_differ` a function that answers yes or no has to say both, for its answer to be the same to mean more
    /// than that it says no of what anybody draws.
    fn both(&self, f: &Asked, answer: &str, they_differ: &str) -> Vec<String> {
        if open(self.names.p, &f.gives).0.as_ref() == &Ty::Bool {
            vec![format!("{answer} and {they_differ}"), format!("not {answer} and {they_differ}")]
        } else {
            vec![they_differ.to_string()]
        }
    }

    fn written(&self, ty: &Ty) -> Option<String> {
        let (n, known) = (self.names, Cell::new(true));
        let name = |d| {
            n.p.name_in(n.home, d).unwrap_or_else(|| {
                known.set(false);
                String::new()
            })
        };
        let text = TyText { p: n.p, name: &name, claim: &str::to_string }.ty(ty);
        known.get().then_some(text)
    }

    /// The parameters of `f`, by their own names.
    fn own(f: &Asked) -> Vec<(String, &Ty)> {
        f.params.iter().map(|(name, ty)| (name.clone(), ty)).collect()
    }

    /// Done twice it is what it is once, or nothing at all.
    fn again(&mut self, f: &Asked) {
        let Some(i) = f.params.iter().position(|(_, ty)| *ty == f.gives) else { return };
        let (once, short) = (f.with(&[]), snake(&f.name));
        let twice = f.with(&[(i, &once)]);
        let does = vec![format!("{once} != {}", f.params[i].0)];
        let says = format!("`{}` done twice gives what it gives once", f.name);
        let claim = format!("{twice} == {once}");
        self.push(
            51,
            &[f],
            format!("{short}_twice_is_once"),
            Self::own(f),
            says,
            Claim { text: claim, needs: does.clone() },
        );
        let says = format!("`{}` done twice gives back what it was given", f.name);
        let claim = format!("{twice} == {}", f.params[i].0);
        self.push(50, &[f], format!("{short}_undoes_itself"), Self::own(f), says, Claim { text: claim, needs: does });
    }

    /// `g` gives back what `f` was given.
    fn back(&mut self, f: &Asked, g: &Asked) {
        let ([(x, from)], [(_, to)]) = (&f.params[..], &g.params[..]) else { return };
        let some = |ty: &Ty, of: &Ty| matches!(ty, Ty::Option(inner) if **inner == *of);
        let (all, one) = (g.gives == *from, some(&g.gives, from));
        // What gives a number from a number is mostly the way back of nothing.
        if !(all || one) || from == to {
            return;
        }
        let is = if one { format!("Some({x})") } else { x.clone() };
        let name = format!("{}_undoes_{}", snake(&g.name), snake(&f.name));
        let says = format!("`{}` gives back what `{}` was given", g.name, f.name);
        if f.gives == *to {
            let claim = format!("{} == {is}", g.of(&f.of(x)));
            self.push(48, &[f, g], name, Self::own(f), says, Claim::plain(claim));
        } else if some(&f.gives, to) {
            let claim = format!("{}.is(Some(made)) implies {} == {is}", f.of(x), g.of("made"));
            self.push(49, &[f, g], name, Self::own(f), says, Claim::plain(claim));
        }
    }

    /// Two arguments of one type in each other's place.
    fn turned(&mut self, f: &Asked) {
        let two = (1..f.params.len()).find(|i| f.params[*i].1 == f.params[i - 1].1);
        let Some((i, j)) = two.map(|j| (j - 1, j)) else { return };
        let (a, b, short) = (&f.params[i].0, &f.params[j].0, snake(&f.name));
        let (there, back) = (f.with(&[]), f.with(&[(i, b), (j, a)]));
        let says = format!("`{}` gives the same whichever of {a} and {b} comes first", f.name);
        let needs = self.both(f, &there, &format!("{a} != {b}"));
        let claim = format!("{there} == {back}");
        self.push(52, &[f], format!("{short}_either_way"), Self::own(f), says, Claim { text: claim, needs });
        match open(self.names.p, &f.gives).0.as_ref() {
            Ty::Bool => {
                let says = format!("`{}` is never true both ways round", f.name);
                let claim = format!("{there} implies not {back}");
                self.push(53, &[f], format!("{short}_one_way"), Self::own(f), says, Claim::plain(claim));
            }
            _ if unit(self.names.p, &f.gives) == Some(Ty::Int) => {
                let says = format!("`{}` changes its sign when {a} and {b} change places", f.name);
                let claim = format!("{there} == 0 - {back}");
                let needs = vec![format!("{there} != 0")];
                self.push(
                    53,
                    &[f],
                    format!("{short}_turns_its_sign"),
                    Self::own(f),
                    says,
                    Claim { text: claim, needs },
                );
            }
            _ => {}
        }
    }

    /// What a function of a list gives for one, for two, for the same in another order.
    fn of_a_list(&mut self, f: &Asked, all: &[Asked]) {
        let list = f.params.iter().enumerate().find_map(|(i, (name, ty))| match ty {
            Ty::List(item) => Some((i, name.clone(), &**item)),
            _ => None,
        });
        let Some((i, xs, item)) = list else { return };
        let (short, whole) = (snake(&f.name), f.with(&[]));
        // The list is spoken of by its items; the other parameters keep their names.
        let items = |names: &[&str]| -> Vec<(String, &Ty)> {
            let others =
                f.params.iter().enumerate().filter(|(at, _)| *at != i).map(|(_, (name, ty))| (name.clone(), ty));
            names.iter().map(|x| ((*x).to_string(), item)).chain(others).collect()
        };
        if f.params.iter().any(|(name, _)| ["one", "other", "more"].contains(&name.as_str())) {
            return;
        }
        let is_optional = matches!(&f.gives, Ty::Option(of) if **of == *item);
        if f.gives == *item || is_optional {
            let is = if is_optional { "Some(one)" } else { "one" };
            let says = format!("`{}` of one alone is that one", f.name);
            let claim = format!("{} == {is}", f.with(&[(i, "[one]")]));
            self.push(47, &[f], format!("{short}_of_one"), items(&["one"]), says, Claim::plain(claim));
        }
        for g in all.iter().filter(|g| g.id != f.id && g.gives == f.gives && f.params.len() == 1) {
            if let [(_, a), (_, b)] = &g.params[..]
                && a == item
                && b == item
            {
                let says = format!("`{}` of two is `{}` of the two", f.name, g.name);
                let two = g.call(&["one".to_string(), "other".to_string()]);
                let claim = format!("{} == {two}", f.with(&[(i, "[one, other]")]));
                let name = format!("{short}_of_two_is_{}", snake(&g.name));
                self.push(46, &[f, g], name, items(&["one", "other"]), says, Claim::plain(claim));
            }
        }
        let says = format!("`{}` gives the same in whatever order {} come", f.name, words(&xs));
        let claim = format!("{} == {whole}", f.with(&[(i, &format!("{xs}.reversed()"))]));
        let differs = format!("{xs}.reversed() != {xs}");
        let mut needs = self.both(f, &whole, &differs);
        if needs.len() == 1 {
            // A function that never minds more than one item has no order to mind.
            let less = |of: &str| format!("{whole} != {}", f.with(&[(i, &format!("{xs}.{of}(1)"))]));
            needs = vec![format!("{differs} and {} and {}", less("take"), less("drop"))];
        }
        self.push(54, &[f], format!("{short}_in_any_order"), Self::own(f), says, Claim { text: claim, needs });
        if f.gives == *item {
            let says = format!("what `{}` gives is one of {}", f.name, words(&xs));
            let claim = format!("{xs}.size > 0 implies {whole} in {xs}");
            self.push(48, &[f], format!("{short}_is_one_of_them"), Self::own(f), says, Claim::plain(claim));
        }
        if f.gives == f.params[i].1 {
            let says = format!("`{}` gives as many as it is given", f.name);
            self.push(
                49,
                &[f],
                format!("{short}_keeps_the_number"),
                Self::own(f),
                says,
                Claim { text: format!("{whole}.size == {xs}.size"), needs: vec![format!("{whole} != {xs}")] },
            );
            let says = format!("`{}` gives nothing that it was not given", f.name);
            self.push(
                49,
                &[f],
                format!("{short}_adds_nothing"),
                Self::own(f),
                says,
                Claim { text: format!("{whole}.all(x => x in {xs})"), needs: vec![format!("{whole}.size > 0")] },
            );
        }
        if let Some(zero) = unit(self.names.p, &f.gives).and_then(|unit| self.names.zero(&unit)) {
            let mut params = Self::own(f);
            params.push(("more".into(), &f.params[i].1));
            let of_more = f.with(&[(i, "more")]);
            let claim = format!("{} == {whole} + {of_more}", f.with(&[(i, &format!("{xs} + more"))]));
            let needs = vec![format!("{whole} != {zero} and {of_more} != {zero}")];
            let says = format!("`{}` of two lists together is that of the one and that of the other", f.name);
            self.push(47, &[f], format!("{short}_adds_up"), params, says, Claim { text: claim, needs });
        }
    }

    /// A number that is given has to do with the numbers that were given.
    fn beside_its_arguments(&mut self, f: &Asked) {
        let p = self.names.p;
        let Some(gives) = unit(p, &f.gives) else { return };
        let (short, whole) = (snake(&f.name), f.with(&[]));
        for (i, (x, ty)) in f.params.iter().enumerate() {
            if open(p, ty).0.as_ref() == &Ty::Bool {
                for (op, does) in [("<=", "more"), (">=", "less")] {
                    let says = format!("`{}` is never {does} when {} is true than when it is false", f.name, words(x));
                    let (with, without) = (f.with(&[(i, "true")]), f.with(&[(i, "false")]));
                    let (claim, needs) = (format!("{with} {op} {without}"), vec![format!("{with} != {without}")]);
                    let params = Self::own(f).into_iter().filter(|(name, _)| name != x).collect();
                    let name = format!("{short}_never_{does}_with_{}", snake(x));
                    self.push(45, &[f], name, params, says, Claim { text: claim, needs });
                }
                continue;
            }
            let Some(of) = unit(p, ty) else { continue };
            if of == gives {
                for (op, does) in [("<=", "more"), (">=", "less")] {
                    let says = format!("`{}` is never {does} than {}", f.name, words(x));
                    let name = format!("{short}_never_{does}_than_{}", snake(x));
                    self.push(55, &[f], name, Self::own(f), says, Claim::plain(format!("{whole} {op} {x}")));
                }
            }
            let next = format!("more_{x}");
            for (op, does) in [("<=", "lower"), (">=", "higher")] {
                let says = format!("more {} never makes `{}` {does}", words(x), f.name);
                let further = f.with(&[(i, &next)]);
                let claim = format!("{x} <= {next} implies {whole} {op} {further}");
                let needs = vec![format!("{x} <= {next} and {whole} != {further}")];
                let mut params = Self::own(f);
                params.push((next.clone(), ty));
                let name = format!("{short}_never_{does}_for_more_{}", snake(x));
                self.push(56, &[f], name, params, says, Claim { text: claim, needs });
            }
        }
    }
}
