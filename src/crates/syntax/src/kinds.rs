//! The kinds of declarations by the words other languages have for them.

/// What other languages call a kind of declaration, the kind it is here, and how one is written.
const KINDS: &[(&[&str], &str, &str)] = &[
    (
        &["def", "func", "function", "fun", "proc", "sub", "method", "defun"],
        "fn",
        "`fn price(cups: Int) -> Int = cups * 3;`",
    ),
    (
        &["struct", "class", "interface", "record", "enum", "data", "typedef", "newtype"],
        "type",
        "`type Order(cups: Int);`, `type Size = Small | Large;`",
    ),
    (
        &["var", "let", "val", "global", "static"],
        "state",
        "`state cups: Int = 0;`; one that never changes is a `const`",
    ),
    (&["import", "include", "require", "from", "using"], "use", "`use shop.stock;`"),
    (&["it", "describe", "spec", "scenario"], "test", "`test one_cup = { buy(1); assert cups == 1; }`"),
    (
        &["invariant", "theorem", "axiom", "property"],
        "law",
        "`law never_below(t: Trace[buy]) = t.states.all(w => w.cups >= 0);`",
    ),
];

/// What `word` is here, when another language begins a declaration with it.
pub fn kind_meant(word: &str) -> Option<(&'static str, &'static str)> {
    KINDS.iter().find(|(theirs, ..)| theirs.contains(&word)).map(|(_, ours, form)| (*ours, *form))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_means_one_kind_and_is_none_of_ours() {
        let theirs: Vec<&str> = KINDS.iter().flat_map(|(theirs, ..)| theirs.iter().copied()).collect();
        for (i, word) in theirs.iter().enumerate() {
            assert!(!theirs[..i].contains(word), "{word} is there twice");
            assert!(KINDS.iter().all(|(_, ours, _)| ours != word), "{word} is ours");
        }
        assert_eq!(kind_meant("def").map(|(ours, _)| ours), Some("fn"));
        assert_eq!(kind_meant("rule"), None);
    }
}
