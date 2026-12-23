//! Names that other languages have for what this one calls something else: the types of a first program, the value that
//! is not there, what prints and what counts.

/// What a name is here: the word in its place where one alone will do, and what is said of it.
pub(crate) struct Ours {
    pub(crate) word: Option<&'static str>,
    pub(crate) says: &'static str,
}

/// Of the language, and nothing a program may write while the toolchain does not have it.
const NOT_YET: &str = "the language has this, and this toolchain does not have it yet";
const RANGE: &str = "a number with a limit is a range: `type Byte = 0..=255;`";
const TIME: &str = "a time and a length of time are a `Time`: `const wait: Time = 5min;`";

const NAMES: &[(&[&str], Option<&str>, &str)] = &[
    (&["String", "string", "str", "Str", "char", "Char"], Some("Text"), "a text is a `Text`"),
    (&["bool", "boolean", "Boolean"], Some("Bool"), "a truth value is a `Bool`"),
    (
        &["int", "Integer", "integer", "number", "Number", "long", "BigInt"],
        Some("Int"),
        "a whole number is an `Int`, of any size",
    ),
    (
        &["double", "float", "Double", "f64", "f32"],
        Some("Float"),
        "a number with a point is a `Float`, or a `Decimal[2]` where every cent counts",
    ),
    (&["Money"], None, "an amount names its currency: `Money[EUR]`"),
    (&["usize", "isize", "byte", "short"], None, RANGE),
    (&["Token", "Regex"], None, NOT_YET),
    (&["URL", "Uri", "URI"], Some("Url"), "an address is a `Url`: `url\"https://a.example/\"`"),
    (&["DateTime", "Instant", "Duration", "Timestamp"], Some("Time"), TIME),
    (&["Vec", "Seq", "array", "list", "vector"], Some("List"), "a list is a `List[T]`"),
    (&["HashMap", "Dict", "dict", "Hash", "BTreeMap", "dictionary"], Some("Map"), "a map is a `Map[K, V]`"),
    (&["HashSet", "BTreeSet"], Some("Set"), "a set is a `Set[T]`"),
    (&["Optional", "Maybe", "Nullable"], Some("Option"), "a value that may not be there is an `Option[T]`"),
    (&["void", "Void", "Unit"], Some("()"), "what gives nothing gives `()`"),
    (
        &["null", "nil", "None", "undefined", "Nothing"],
        Some("none"),
        "a value that is not there is `none`, of an `Option[T]`",
    ),
    (&["True", "TRUE"], Some("true"), "it is `true`"),
    (&["False", "FALSE"], Some("false"), "it is `false`"),
    (
        &["Result", "Either", "Promise"],
        None,
        "a call gives its value, and `fail Short` refuses: the type says the value alone, `-> Int`",
    ),
    (&["expect", "assertEqual", "assertEquals", "assert_eq"], None, "a test says `assert a == b;`"),
    (&["self"], None, "there is no object around a function: it takes the value as a parameter"),
    (&["this"], None, "there is no object around a rule: a module has its `state`"),
    (&["len", "length"], None, "how many there are is asked of the value: `xs.size`"),
    (
        &["print", "println", "printf", "puts", "echo", "console"],
        None,
        "a rule tells its user with `out.line(text);`, in a module that says `use cli;`",
    ),
    (
        &["throw", "raise", "panic", "exit"],
        None,
        "a rule refuses with `fail Name`, or before it begins with `@guard(condition else Name)`",
    ),
    (&["range"], None, "a range is `1..=9`, or `0..<9` without its end"),
    (&["Math", "math"], None, "a number has it: `a.max(b)`, `n.abs()`, `a.div(b, floor)`"),
    (&["break", "continue"], None, "a loop ends when what it asks no longer holds, or with the body, by `return`"),
];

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
    let row = NAMES.iter().find(|(theirs, ..)| theirs.contains(&name))?;
    Some(Ours { word: row.1, says: row.2 })
}

#[cfg(test)]
mod tests {
    use super::{NAMES, called};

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

    #[test]
    fn a_name_is_one_thing_here_and_no_name_of_ours() {
        let theirs: Vec<&str> = NAMES.iter().flat_map(|(theirs, ..)| theirs.iter().copied()).collect();
        let ours: Vec<&str> = NAMES.iter().filter_map(|(_, word, _)| *word).collect();
        for (i, name) in theirs.iter().enumerate() {
            assert!(!theirs[..i].contains(name) && !ours.contains(name), "{name}");
        }
    }
}
