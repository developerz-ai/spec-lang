//! What a code teaches: the family a model knows it by, and the lesson that
//! goes with it. Both are text in this crate, `families.md` and `lessons.md`,
//! which its tests hold against the registry, the card and the toolchain.

const FAMILIES: &str = include_str!("../families.md");
const LESSONS: &str = include_str!("../lessons.md");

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

/// The line of the card that applies to a code, and one minimal correct form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lesson {
    /// Word for word from `docs/idea/01-language-card.md`.
    pub card: &'static str,
    /// A program that loads, checks and tests green.
    pub form: &'static str,
}

/// The lesson of a code; `None` when no line of the card answers it.
pub fn lesson(code: &str) -> Option<Lesson> {
    let section =
        LESSONS.split("\n## ").skip(1).find(|s| s.lines().next().into_iter().flat_map(quoted).any(|c| c == code))?;
    let card = section.lines().find_map(|l| l.strip_prefix("> "))?;
    let (_, form) = section.split_once("\n```slg\n")?;
    Some(Lesson { card, form: form.split_once("\n```")?.0 })
}

/// The parts of a line in back quotes.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('`').skip(1).step_by(2)
}
