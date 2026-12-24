//! What a name that means nothing here is in the language it comes from.

use spec_lang_diag::name_elsewhere;

/// What a name is here: the word in its place where one alone will do, and what is said of it.
pub(crate) struct Ours {
    pub(crate) word: Option<&'static str>,
    pub(crate) says: &'static str,
}

/// Words of this language that mean nothing as they stand.
const NOT_ALONE: &[(&str, &str)] = &[("Money", "an amount names its currency: `Money[EUR]`")];

/// Functions of other languages that are a member here: how many arguments, and what stands behind the first.
const MEMBERS: &[(&[&str], usize, &str)] = &[
    (&["len", "length", "count"], 1, "size"),
    (&["sum"], 1, "sum()"),
    (&["max"], 1, "max()"),
    (&["min"], 1, "min()"),
    (&["max"], 2, "max(#)"),
    (&["min"], 2, "min(#)"),
    (&["abs"], 1, "abs()"),
    (&["sorted"], 1, "sort()"),
    (&["reversed"], 1, "reversed()"),
    (&["round"], 1, "round(half_even)"),
    (&["float", "double", "Float"], 1, "float"),
    (&["Decimal"], 1, "decimal"),
];

/// What a call of `name` with `args`, as they are written, is here: `sum(xs)` is `xs.sum()`.
pub(crate) fn called(name: &str, args: &[&str]) -> Option<(String, &'static str)> {
    match (name, args) {
        ("str" | "string" | "String" | "Text", [x]) => {
            let plain = !x.contains(['"', '{', '}', '\\', '\n']);
            plain.then(|| (format!("\"{{{x}}}\""), "a value is written into a text in braces"))
        }
        ("range", [end]) => Some((format!("0..<{}", receiver(end)), "a range without its end is `0..<9`")),
        ("range", [from, end]) => {
            Some((format!("{}..<{}", receiver(from), receiver(end)), "a range without its end is `0..<9`"))
        }
        (_, [of, rest @ ..]) => {
            let (_, _, member) = MEMBERS.iter().find(|(names, n, _)| names.contains(&name) && *n == args.len())?;
            let member = member.replace('#', rest.first().unwrap_or(&""));
            Some((format!("{}.{member}", receiver(of)), "it is asked of the value: `xs.size`, `a.max(b)`"))
        }
        _ => None,
    }
}

/// `text` as what stands before a dot: in parentheses, unless it is a name, a call or an item.
fn receiver(text: &str) -> String {
    let mut depth = 0_i32;
    let is_whole = !text.contains("..")
        && text.chars().all(|c| {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => return depth > 0 || c.is_alphanumeric() || matches!(c, '_' | '.'),
            }
            true
        });
    if is_whole { text.to_string() } else { format!("({text})") }
}

/// What `name` is here. Only for one that means nothing in the program.
pub(crate) fn ours(name: &str) -> Option<Ours> {
    if let Some((_, says)) = NOT_ALONE.iter().find(|(word, _)| *word == name) {
        return Some(Ours { word: None, says });
    }
    name_elsewhere(name).map(|row| Ours { word: row.word, says: row.says })
}

#[cfg(test)]
mod tests {
    use super::called;

    #[test]
    fn a_call_is_the_member_that_does_it() {
        let ours = |name: &str, args: &[&str]| called(name, args).map(|(text, _)| text).unwrap_or_default();
        assert_eq!(ours("len", &["xs"]), "xs.size");
        assert_eq!(ours("sum", &["xs.map(it + 1)"]), "xs.map(it + 1).sum()");
        assert_eq!(ours("max", &["a + 1", "b"]), "(a + 1).max(b)");
        assert_eq!(ours("range", &["2", "xs[0]"]), "2..<xs[0]");
        assert_eq!(ours("str", &["a.b"]), "\"{a.b}\"");
        assert_eq!(ours("str", &["\"a\""]), "");
        assert_eq!(ours("max", &["a", "b", "c"]), "");
    }
}
