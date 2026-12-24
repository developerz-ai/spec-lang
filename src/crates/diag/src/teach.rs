//! What a code teaches: the family a model knows it by, and the lesson that
//! goes with it; and the lesson of a word of the language. They are text in
//! this crate, `families.md`, `lessons.md` and `words.md`, which its tests hold
//! against the registry, the card and the toolchain.

const FAMILIES: &str = include_str!("../families.md");
const LESSONS: &str = include_str!("../lessons.md");
const WORDS: &str = include_str!("../words.md");

/// The family of a fine code: `E-LAW` for `F-LAW`, the code itself when no row of `families.md` holds it.
pub fn family(code: &str) -> &str {
    let holds = |pattern: &str| match pattern.strip_suffix('*') {
        Some(start) => code.starts_with(start),
        None => code == pattern,
    };
    let rows = FAMILIES.lines().filter(|l| l.starts_with("| `"));
    let row = rows.into_iter().find(|row| quoted(row).skip(1).any(holds));
    row.and_then(|row| quoted(row).next()).unwrap_or(code)
}

/// The line of the card that applies to a code or a word, and one minimal correct form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lesson {
    /// Word for word from `docs/idea/01-language-card.md`.
    pub card: &'static str,
    /// What the form cannot show, a line for each; empty for most.
    pub besides: &'static str,
    /// A program that loads, checks and tests green.
    pub form: &'static str,
}

/// The lesson of a code; `None` when no line of the card answers it.
pub fn lesson(code: &str) -> Option<Lesson> {
    section(LESSONS, code)
}

/// The lesson of a word, `law`, `@guard`, `Map`; `None` for one that `words.md` does not have.
pub fn word(word: &str) -> Option<Lesson> {
    section(WORDS, word)
}

/// Every word that has a lesson, in the order of `words.md`.
pub fn words() -> impl Iterator<Item = &'static str> {
    WORDS.lines().filter_map(|l| l.strip_prefix("## ")).flat_map(quoted)
}

/// What the section of `text` whose heading names `what` holds.
fn section(text: &'static str, what: &str) -> Option<Lesson> {
    let is_of = |s: &&str| s.lines().next().into_iter().flat_map(quoted).any(|c| c == what);
    let section = text.split("\n## ").skip(1).find(is_of)?;
    let (says, form) = section.split_once("\n```slg\n")?;
    let says = says.split_once("\n> ")?.1;
    let (card, besides) = says.split_once('\n').unwrap_or((says, ""));
    Some(Lesson { card, besides: besides.trim(), form: form.split_once("\n```")?.0 })
}

impl Lesson {
    /// The lines of [`Lesson::besides`].
    pub fn besides(&self) -> impl Iterator<Item = &'static str> {
        self.besides.lines().filter_map(|l| l.strip_prefix("- "))
    }
}

/// The parts of a line in back quotes.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('`').skip(1).step_by(2)
}
