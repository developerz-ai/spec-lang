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
    (&["Token", "Url", "Regex"], None, NOT_YET),
    (&["DateTime", "Date", "Instant", "Duration", "Timestamp"], Some("Time"), TIME),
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
];

/// What `name` is here. Only for one that means nothing in the program.
pub(crate) fn ours(name: &str) -> Option<Ours> {
    let row = NAMES.iter().find(|(theirs, ..)| theirs.contains(&name))?;
    Some(Ours { word: row.1, says: row.2 })
}

#[cfg(test)]
mod tests {
    use super::NAMES;

    #[test]
    fn a_name_is_one_thing_here_and_no_name_of_ours() {
        let theirs: Vec<&str> = NAMES.iter().flat_map(|(theirs, ..)| theirs.iter().copied()).collect();
        let ours: Vec<&str> = NAMES.iter().filter_map(|(_, word, _)| *word).collect();
        for (i, name) in theirs.iter().enumerate() {
            assert!(!theirs[..i].contains(name) && !ours.contains(name), "{name}");
        }
    }
}
