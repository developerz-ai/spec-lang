//! What other languages have a word for, and what it is here. One table for whoever meets such a word: the compiler,
//! for which it is a name that means nothing, and `spec-lang explain`, which is asked for it.

/// Words that mean one thing, and what that is here.
#[derive(Debug)]
pub struct Elsewhere {
    pub names: &'static [&'static str],
    /// What takes the place of the word in a program, where one word does.
    pub word: Option<&'static str>,
    /// The topic of `spec-lang explain` that has a program with it.
    pub topic: &'static str,
    pub says: &'static str,
}

const RANGE: &str = "a number with a limit is a range: `type Byte = 0..=255;`";
const TIME: &str = "a time and a length of time are a `Time`: `const wait: Time = 5min;`";
const RECORD: &str = "fields together are a record: `type Order(size: Size, cups: Int);`";
const RULE: &str = "what changes something is a `rule`, all of it or nothing; no lock and no transaction is written";
const STATE: &str = "what the program remembers is a `state` of its module: `state cards: Map[Person, Int];`";
const REFUSE: &str = "a rule refuses with `fail Name`, or before it begins with `@guard(condition else Name)`";
const HANDLED: &str = "a failure passes up by itself: `x else 0` says what holds instead, and `match try_call(f())` asks \
                       which one it was";
const PRINT: &str = "a rule tells its user with `out.line(text);`, in a module that says `use cli;`";
const LATER: &str = "what waits for an answer is a `task`; nothing says `async` or `await`";
const DUE: &str = "what happens when a time is over is an edge of a `flow`, `@edge(Open -> Expired, after: 30min)`, or \
                   a rule with `@on(every(1h))`";
const CALLER: &str =
    "who may call is `@access(condition)` over `by`, the caller; whether it may happen now is a `@guard`";
const WORLD: &str = "the world a test begins in is `@given(stamps -> 9, clock.at(0s))`; what is outside, a library \
                     pretends";
const LOOP: &str = "no word leaves a loop or skips a turn: go over less, `for x in xs.filter(x => x > 0) { .. }`, ask \
                    in `while c { .. }`, or put the loop in a `fn` and `return`";
const PART: &str = "a part of a text is `t.drop(from).take(size)`; one letter is a text too";
const PATTERN: &str = "a pattern is a `Regex`: `const slug: Regex = re\"[a-z0-9-]+\"`, asked with `t.matches(slug)`";
const SERVED: &str = "an app listens when a rule that it names has `@on(http.post(\"/orders\"))`, or a `fn` among its \
                      `queries` `@on(http.get(\"/orders\"))`: `spec-lang build` prints it and says how to serve it";
const HASHED: &str = "nothing here hashes a text or encrypts it for a program: a `fn` with the body `foreign rust \"..\"` calls \
                      what its target has for that, and a key that nobody guesses is `random.token()`";
const LISTED: &str = "a list is a `List[T]`";

/// Names that a program written by habit has: of types, of values, of functions that are always there elsewhere.
const NAMES: &[Elsewhere] = &[
    row(&["String", "string", "str", "Str", "char", "Char", "varchar"], Some("Text"), "Text", "a text is a `Text`"),
    row(&["bool", "boolean", "Boolean"], Some("Bool"), "Bool", "a truth value is a `Bool`"),
    row(
        &["int", "Integer", "integer", "number", "Number", "long", "BigInt"],
        Some("Int"),
        "Int",
        "a whole number is an `Int`, of any size",
    ),
    row(
        &["double", "float", "Double", "f64", "f32"],
        Some("Float"),
        "Float",
        "a number with a point is a `Float`, or a `Decimal[2]` where every cent counts",
    ),
    row(&["usize", "isize", "byte", "short"], None, "..=", RANGE),
    row(&["URL", "Uri", "URI"], Some("Url"), "Url", "an address is a `Url`: `url\"https://a.example/\"`"),
    row(&["Pattern", "RegExp", "Regexp"], Some("Regex"), "Regex", PATTERN),
    row(&["DateTime", "Instant", "Duration", "Timestamp"], Some("Time"), "Time", TIME),
    row(&["datetime", "duration", "timestamp", "timedelta"], None, "Time", TIME),
    row(&["Vec", "Seq", "array", "list", "vector"], Some("List"), "List", LISTED),
    row(&["HashMap", "Dict", "dict", "Hash", "BTreeMap", "dictionary"], Some("Map"), "Map", "a map is a `Map[K, V]`"),
    row(&["HashSet", "BTreeSet"], Some("Set"), "Set", "a set is a `Set[T]`"),
    row(
        &["Optional", "Maybe", "Nullable", "nullable"],
        Some("Option"),
        "Option",
        "a value that may not be there is an `Option[T]`",
    ),
    row(&["void", "Void", "Unit"], Some("()"), "rule", "what gives nothing gives `()`"),
    row(
        &["null", "nil", "None", "undefined", "Nothing"],
        Some("none"),
        "none",
        "a value that is not there is `none`, of an `Option[T]`",
    ),
    row(&["True", "TRUE"], Some("true"), "Bool", "it is `true`"),
    row(&["False", "FALSE"], Some("false"), "Bool", "it is `false`"),
    row(
        &["Result", "Either", "Promise"],
        None,
        "fail",
        "a call gives its value, and `fail Short` refuses: the type says the value alone, `-> Int`",
    ),
    row(
        &["expect", "assertEqual", "assertEquals", "assert_eq"],
        None,
        "assert",
        "a test says `assert a == b;`, and of a call what it answers: `buy() -> 3;`",
    ),
    row(&["self"], None, "fn", "there is no object around a function: it takes the value as a parameter"),
    row(&["this"], None, "state", "there is no object around a rule: a module has its `state`"),
    row(&["len", "length"], None, "List.size", "how many there are is asked of the value: `xs.size`"),
    row(&["print", "println", "printf", "puts", "echo", "console"], None, "out.line", PRINT),
    row(&["throw", "raise", "panic", "exit"], None, "fail", REFUSE),
    row(&["range"], None, "..=", "a range is `1..=9`, or `0..<9` without its end"),
    row(&["Math", "math"], None, "Int", "a number has it: `a.max(b)`, `n.abs()`, `a.div(b, floor)`"),
    row(&["break", "continue"], None, "while", LOOP),
];

/// Words for what is done elsewhere. A program may well have one as a name of its own.
const IDEAS: &[Elsewhere] = &[
    row(&["class", "struct", "object", "dataclass", "interface", "trait"], None, "record", RECORD),
    row(&["enum", "variant"], None, "sum", "one of several is a sum: `type Size = Small | Large;`"),
    row(
        &["function", "def", "func", "method", "getter", "selector"],
        None,
        "fn",
        "what only answers is a `fn`: `fn price(cups: Int) -> Int = cups * 3;`",
    ),
    row(&["procedure", "command", "mutation", "action", "transaction", "atomic", "lock", "mutex"], None, "rule", RULE),
    row(&["variable", "database", "db", "table", "repository", "global", "sql"], None, "state", STATE),
    row(&["try", "catch", "except", "rescue", "unwrap", "unwrap_or"], None, "else", HANDLED),
    row(&["count"], None, "List.size", "how many there are is asked of the value: `xs.size`, `xs.filter(..).size`"),
    row(&["loop", "foreach", "forEach", "iterate"], None, "for", "it is `for x in xs { .. }`, or `while c { .. }`"),
    row(&["switch", "case"], None, "match", "a choice by value is `match x { A => 1; B => 2; }`"),
    row(&["ternary", "elif", "elsif"], None, "if", "a choice is a value too: `if a then 1 else if b then 2 else 3`"),
    row(&["async", "await", "future", "thread", "goroutine", "worker", "background", "job"], None, "task", LATER),
    row(
        &["cron", "schedule", "interval", "setInterval", "timer"],
        None,
        "every",
        "a rule that runs again and again \
        says `@on(every(6h))`; a test moves the clock: `clock.advance(6h);`",
    ),
    row(&["deadline", "expire", "expires", "expiry", "ttl", "sleep", "delay", "setTimeout"], None, "@edge", DUE),
    row(
        &["fsm", "state_machine", "workflow", "transition", "lifecycle"],
        None,
        "flow",
        "the moves a value may make are a `flow` over it, an `@edge` each: any other fails `IllegalMove`",
    ),
    row(&["auth", "authorization", "authorize", "permission", "permissions", "role", "acl"], None, "@access", CALLER),
    row(&["exception", "Exception", "throws", "error"], None, "fail", REFUSE),
    row(&["require", "precondition", "validate", "validation", "check"], None, "@guard", REFUSE),
    row(&["invariant"], None, "law", "what must hold whatever is called is a `law` over a `Trace`"),
    row(&["mock", "stub", "fake", "fixture", "setup", "beforeEach", "before_each"], None, "@given", WORLD),
    row(
        &["fuzz", "quickcheck", "forall", "generator"],
        None,
        "property",
        "a test with parameters is asked with drawn values: `test holds(n: 0..=99) = { .. }`",
    ),
    row(&["unittest", "spec", "describe", "scenario"], None, "test", "a test is steps, and what each must answer"),
    row(&["log", "logger", "stdout"], None, "out.line", PRINT),
    row(
        &["import", "include", "from"],
        None,
        "use",
        "`use shop.cart;` gives `cart.total`; `use cli;` a library's words",
    ),
    row(&["export", "public", "private"], None, "pub", "`pub` lets other modules name it; what is not is private"),
    row(&["uuid", "UUID", "guid", "autoincrement"], None, "Id", "an id is an `Id[User]`, and a new one `Id.fresh()`"),
    row(&["rand", "randint"], None, "random", "chance is `random.int(1..=6)`, the same again for a seed"),
    row(&["regex", "regexp"], None, "Regex", PATTERN),
    row(
        &["ceil", "ceiling", "trunc"],
        None,
        "round",
        "a number becomes a whole one by `x.round(ceil)`, and is divided \
        by `a.div(b, ceil)`: `floor`, `ceil`, `trunc`, `half_even`",
    ),
    row(
        &["concat", "format", "sprintf", "f-string"],
        None,
        "interpolation",
        "a text is made in braces: `\"{a}, {b}\"`",
    ),
    row(&["substring", "substr"], None, "Text.take", PART),
    row(&["cache", "memoize"], None, "@memo", "an answer is kept by `@memo(size: 100)` on a `fn` that reads no state"),
    row(&["hash", "digest", "sha256", "bcrypt", "encrypt", "password"], None, "foreign", HASHED),
    row(&["currency", "price"], None, "Money", "an amount is `Money[EUR]`: `2.50EUR * 3`"),
    row(&["todo", "TODO", "unimplemented", "pass"], None, "?", "what is not written yet is a hole: `= ?price;`"),
    row(&["serve", "server", "webserver", "listen", "endpoint", "route", "router"], None, "http.Http", SERVED),
    row(&["main", "entrypoint", "program"], None, "app", "an `app` says which rules make a program"),
    row(
        &["publish", "subscribe", "listener", "observer"],
        None,
        "event",
        "a rule says `paid.emit(id)`, and one with \
        `@on(paid)` hears it",
    ),
];

/// What other languages call a member of a built-in type, and what this one does.
const MEMBERS: &[(&str, &str)] = &[
    ("len", "size"),
    ("length", "size"),
    ("count", "size"),
    ("add", "insert"),
    ("append", "push"),
    ("sort_by", "sort"),
    ("skip", "drop"),
    ("reverse", "reversed"),
    ("includes", "contains"),
    ("has", "contains"),
    ("reduce", "fold"),
    ("index_of", "position"),
    ("indexOf", "position"),
    ("toLowerCase", "lower"),
    ("to_lowercase", "lower"),
    ("downcase", "lower"),
    ("strip", "trim"),
    ("startsWith", "starts_with"),
    ("start_with", "starts_with"),
    ("is_match", "matches"),
    ("fullmatch", "matches"),
    ("some", "any"),
    ("exists", "any"),
    ("every", "all"),
    ("select", "filter"),
    ("detect", "find"),
    ("collect", "map"),
    ("flatMap", "flat_map"),
    ("groupBy", "group_by"),
    ("inject", "fold"),
    ("uniq", "distinct"),
    ("unique", "distinct"),
    ("delete", "remove"),
    ("sortBy", "sort"),
    ("sort_by_key", "sort"),
    ("sorted", "sort"),
    ("orderBy", "sort"),
    ("order_by", "sort"),
    ("push_back", "push"),
    ("toList", "list"),
    ("to_list", "list"),
    ("characters", "chars"),
    ("toCharArray", "chars"),
    ("splitlines", "lines"),
    ("endswith", "ends_with"),
    ("startswith", "starts_with"),
    ("to_int", "int"),
    ("toInt", "int"),
    ("to_i", "int"),
    ("parse_int", "int"),
];

const fn row(
    names: &'static [&'static str],
    word: Option<&'static str>,
    topic: &'static str,
    says: &'static str,
) -> Elsewhere {
    Elsewhere { names, word, topic, says }
}

/// What `name` is here, which is always there in another language.
pub fn name_elsewhere(name: &str) -> Option<&'static Elsewhere> {
    NAMES.iter().find(|row| row.names.contains(&name))
}

/// What does here what `word` does elsewhere.
pub fn idea_elsewhere(word: &str) -> Option<&'static Elsewhere> {
    IDEAS.iter().find(|row| row.names.contains(&word))
}

/// The member of a built-in type that is called `name` elsewhere.
pub fn member_elsewhere(name: &str) -> Option<&'static str> {
    MEMBERS.iter().find(|(theirs, _)| *theirs == name).map(|(_, ours)| *ours)
}

/// Every row of names and ideas.
pub fn all_elsewhere() -> impl Iterator<Item = &'static Elsewhere> {
    NAMES.iter().chain(IDEAS)
}

#[cfg(test)]
mod tests {
    use super::all_elsewhere;

    #[test]
    fn a_name_is_one_thing_here_and_no_word_of_ours() {
        let theirs: Vec<&str> = all_elsewhere().flat_map(|row| row.names).copied().collect();
        for (i, name) in theirs.iter().enumerate() {
            let is_ours = all_elsewhere().any(|row| row.word == Some(name)) || crate::word(name).is_some();
            // Words in one place, a claim or a lesson, and names that mean nothing in any other.
            let is_ours = is_ours && !["self", "range"].contains(name);
            assert!(!theirs[..i].contains(name) && !is_ours, "{name}");
        }
    }
}
