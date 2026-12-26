//! Which of what is gone may be which of what is new, where neither the lock file nor the text says that it only has
//! another name: the name was changed by another tool, and something else with it.

use super::ask::params_of;
use super::pair::{Pairs, Which, params};
use spec_lang_engine::display::show_ty;
use spec_lang_ident::DeclEntry;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::lexer::lex_from;
use std::collections::BTreeMap;

/// How much two declarations have to say alike, in hundredths of their words. A guess hides nothing: whatever the one
/// that is gone guaranteed is looked for in the other.
const ALIKE: usize = 75;

/// A declaration that is gone and one that is new, which look like one under two names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guess {
    pub then: String,
    pub now: String,
    /// No other that is gone looks like this new one, and no other new one like what is gone.
    pub is_only: bool,
}

/// The words of a declaration, and how often each stands there.
type Words<'p> = BTreeMap<&'p str, usize>;

/// Every pair that looks alike, in the order of the old program. `renamed` are names of the old program that are found again
/// word for word under another one: what is new beside that may be one of them all the same, and never the only one.
pub(crate) fn alike(pairs: &Pairs<'_>, renamed: &dyn Fn(&str) -> bool) -> Vec<Guess> {
    let some = |which: Which, is_one: &dyn Fn(&DeclEntry) -> bool| -> Vec<(DeclRef, Words<'_>)> {
        let decls = pairs.index(which).decls.iter().filter(|e| is_one(e)).map(|e| e.r);
        decls.filter_map(|d| Some((d, words(pairs.program(which), d)?))).collect()
    };
    let is_alone = |which: Which, e: &DeclEntry| pairs.there(which, e.r).is_none();
    let gone = some(Which::Old, &|e| is_alone(Which::Old, e) || renamed(&e.name));
    let new = some(Which::New, &|e| is_alone(Which::New, e));
    let mut fit = Vec::new();
    for (d, x) in &gone {
        fit.extend(
            new.iter().filter(|(e, y)| share(x, y) >= ALIKE && takes_the_same(pairs, [*d, *e])).map(|(e, _)| (*d, *e)),
        );
    }
    let name = |which: Which, d: DeclRef| pairs.index(which).get(d).map(|e| e.name.clone());
    let guess = |&(d, e): &(DeclRef, DeclRef)| {
        let then = name(Which::Old, d)?;
        let is_only = !renamed(&then) && fit.iter().filter(|(a, b)| *a == d || *b == e).count() == 1;
        Some(Guess { then, now: name(Which::New, e)?, is_only })
    };
    fit.iter().filter_map(guess).collect()
}

/// Whether two declarations are of one kind and take the same: parameters of the same names and types, a state the same
/// values.
fn takes_the_same(pairs: &Pairs<'_>, [a, b]: [DeclRef; 2]) -> bool {
    let [p, q] = [pairs.program(Which::Old), pairs.program(Which::New)];
    let of = |p: &Program, d: DeclRef| match d {
        DeclRef::State(s) => vec![(String::new(), show_ty(p, &p.state(s).ty))],
        _ => {
            let all: Vec<&Param> = params_of(p, d).into_iter().flatten().collect();
            params(p, &all).into_iter().map(|x| (x.name.to_string(), x.ty)).collect()
        }
    };
    p.kind_of(a) == q.kind_of(b) && of(p, a) == of(q, b)
}

fn share(x: &Words<'_>, y: &Words<'_>) -> usize {
    let both: usize = x.iter().map(|(word, n)| *n.min(y.get(word).unwrap_or(&0))).sum();
    200 * both / (x.values().sum::<usize>() + y.values().sum::<usize>()).max(1)
}

/// The words behind its notes, but for its own name.
fn words(p: &Program, d: DeclRef) -> Option<Words<'_>> {
    let tree = p.ast_of(d)?;
    let text = p.snippet(Span { lo: tree.kind.span.lo, ..tree.span });
    let mut out = Words::new();
    for token in lex_from(tree.span.file, text, 0) {
        let word = text.get(token.span.lo as usize..token.span.hi as usize).unwrap_or_default();
        if !word.is_empty() && word != tree.name.name {
            *out.entry(word).or_default() += 1;
        }
    }
    Some(out)
}
