//! `explain`: a code, a word of the language or a lesson, each shown by programs the gate runs. What the toolchain says
//! of a wrong program is not written down here: the program of `src/golden/` is checked and tested on the spot.

mod library;

use self::library::Shelf;
use crate::test::{self, Suite};
use crate::{Overlay, Project, prove};
use spec_lang_cache::Store;
use spec_lang_diag::{CODES, Diag, idea_elsewhere, lesson, member_elsewhere, name_elsewhere, word, words};
use spec_lang_ir::{LibPath, Texts, nearest};
use spec_lang_ledger::Ledger;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::Config;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The file of a case that `spec-lang prove` is run on, with its flags.
const FLAGS: &str = "prove";

/// The case that shows what people mostly do to get a code. Without one it is the shortest.
const USUAL: &str = "usual";

/// A program of `src/golden/`, by its path from there: `E-OPEN/division`.
struct Case {
    name: &'static str,
    /// Its files, by their paths below it.
    files: &'static [(&'static str, &'static str)],
}

include!(concat!(env!("OUT_DIR"), "/golden.rs"));

/// `docs/learn/`, in the order it is read.
pub const LESSONS: [(&str, &str); 10] = [
    ("cup_price.slg", include_str!("../../../../docs/learn/cup_price.slg")),
    ("sleeve.slg", include_str!("../../../../docs/learn/sleeve.slg")),
    ("sizes.slg", include_str!("../../../../docs/learn/sizes.slg")),
    ("ten_cups.slg", include_str!("../../../../docs/learn/ten_cups.slg")),
    ("stamps.slg", include_str!("../../../../docs/learn/stamps.slg")),
    ("full_card.slg", include_str!("../../../../docs/learn/full_card.slg")),
    ("cards.slg", include_str!("../../../../docs/learn/cards.slg")),
    ("free_cup.slg", include_str!("../../../../docs/learn/free_cup.slg")),
    ("two_cards.slg", include_str!("../../../../docs/learn/two_cards.slg")),
    ("counter.slg", include_str!("../../../../docs/learn/counter.slg")),
];

/// All of the lessons at once, for a reader who wants the language and not the way to it.
const LANGUAGE: &str = "language";
/// The codes, a line each.
const ALL_CODES: &str = "codes";

/// What is said of one thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub topic: String,
    pub says: String,
    pub programs: Vec<Shown>,
    /// What gets a code besides, each in a few words.
    pub also: Vec<String>,
    pub more: Vec<String>,
}

/// A program, and what the toolchain says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub source: String,
    pub answer: Option<String>,
}

/// The page of `topic`, or of what there is to ask for. The words of libraries are those that a program in `dir`, or in
/// a directory of it, can `use`.
pub fn explain(topic: Option<&str>, dir: &Path) -> Result<Page, String> {
    let mut libs = LibPath::for_project(dir);
    libs.dirs.splice(..0, Some(dir.join("libs")).filter(|libs| libs.is_dir()));
    let Some(topic) = topic else { return Ok(contents(&Shelf::of(&libs))) };
    if topic == LANGUAGE {
        return Ok(language());
    }
    if topic == ALL_CODES {
        return Ok(codes());
    }
    if let Some(n) = topic.parse::<usize>().ok().filter(|n| (1..=LESSONS.len()).contains(n)) {
        return Ok(lesson_page(n));
    }
    let code = topic.to_uppercase();
    let (code, case) = code
        .split_once('/')
        .map_or((code.as_str(), None), |(code, _)| (code, topic.split_once('/').map(|(_, name)| name)));
    if let Some(row) = rows().find(|r| r.code == code) {
        return of_code(&row, case);
    }
    let shelf = Shelf::of(&libs);
    // `int` is a function of the library text, and whoever asks for it means a number.
    let is_known_elsewhere = word(topic).is_none() && name_elsewhere(topic).is_some();
    let of_theirs = || of_another_language(topic, &shelf, &libs);
    // A library has a word `error`, `cron` or `log`; elsewhere it may be another thing.
    let of_ours = || {
        let page = of_topic(topic, &shelf, &libs)?;
        let row = idea_elsewhere(topic).filter(|_| word(topic).is_none());
        let also = row.map(|row| format!("what other languages call so may be `{}` here: {}", row.topic, row.says));
        Some(also.into_iter().fold(page, Page::and))
    };
    let page = if is_known_elsewhere { of_theirs() } else { of_ours().or_else(of_theirs) };
    let known = rows().map(|r| r.code.to_string()).chain(words().map(str::to_string)).chain(shelf.names());
    let known: BTreeSet<String> = known.collect();
    // `Record` for `record`: where one name alone differs in nothing else, that is what is asked for.
    let mut alike = known.iter().filter(|name| *name != topic && name.eq_ignore_ascii_case(topic));
    let meant = alike.next().filter(|_| alike.next().is_none());
    page.or_else(|| meant.and_then(|name| of_topic(name, &shelf, &libs))).ok_or_else(|| {
        // Codes are written in capitals, words in small letters.
        let near = nearest(topic, known.iter()).or_else(|| nearest(&topic.to_uppercase(), known.iter()));
        match near {
            Some(near) => format!("nothing is called `{topic}`: did you mean `{near}`?"),
            None => format!("nothing is called `{topic}`: `explain` alone says what there is"),
        }
    })
}

/// A word of the language or of a library.
fn of_topic(topic: &str, shelf: &Shelf, libs: &LibPath) -> Option<Page> {
    let of_language = of_word(topic).map(|page| {
        let page = shelf.members_of(topic).into_iter().flat_map(|m| m.programs).fold(page, |mut page, members| {
            page.programs.push(members);
            page
        });
        // `http.secret` is a call, and no other `@secret`.
        let is_like = |w: &&library::Word| w.is_a_note() || !topic.starts_with('@');
        match shelf.find(topic).into_iter().find(is_like) {
            Some(word) if word.is_of_core() => {
                page.and(format!("how it is declared: `spec-lang explain {}`", word.full()))
            }
            Some(word) => page.and(format!("a library has another `{topic}`: `spec-lang explain {}`", word.full())),
            None => page,
        }
    });
    let of_library = of_language.or_else(|| shelf.page(topic, libs));
    // Every word of the language is there without a library, whatever one calls that.
    let of_core = || of_word(topic.strip_prefix("core.")?);
    of_library.or_else(of_core).or_else(|| refused(topic))
}

/// What does here what `topic` does elsewhere: `class`, `state machine`, `toLowerCase`, `for loop`.
fn of_another_language(topic: &str, shelf: &Shelf, libs: &LibPath) -> Option<Page> {
    let named = |name: &str| {
        let row = name_elsewhere(name).or_else(|| idea_elsewhere(name)).map(|row| (row.topic, row.says.to_string()));
        row.or_else(|| member_elsewhere(name).map(|ours| (ours, format!("a value has `{ours}`"))))
    };
    let topic = topic.trim_start_matches('@').trim_end_matches("()");
    let one = topic.split([' ', '-']).collect::<Vec<_>>().join("_");
    if let Some((ours, says)) = [topic, &one, &one.to_lowercase()].into_iter().find_map(named) {
        let mut page = of_topic(ours, shelf, libs)?;
        page.says = format!("another word for what is here `{ours}`: {says}\n\n{ours}: {}", page.says);
        page.topic = topic.to_string();
        return Some(page.and(format!("`spec-lang explain {ours}`: all of it")));
    }
    let mut parts = topic.split([' ', '-', '_']).filter(|part| *part != topic);
    parts.find_map(|part| of_topic(part, shelf, libs).or_else(|| of_another_language(part, shelf, libs)))
}

impl Page {
    fn new(topic: &str, says: impl Into<String>) -> Page {
        Page { topic: topic.to_string(), says: says.into(), programs: Vec::new(), also: Vec::new(), more: Vec::new() }
    }

    fn shows(mut self, title: impl Into<String>, source: &str, answer: Option<String>) -> Page {
        self.programs.push(Shown { title: title.into(), source: source.trim_end().to_string(), answer });
        self
    }

    fn and(mut self, more: impl Into<String>) -> Page {
        self.more.push(more.into());
        self
    }

    pub fn json(&self) -> Object {
        let shown = |p: &Shown| {
            Object::new().set("title", &p.title).set("source", &p.source).set_opt("answer", p.answer.as_ref())
        };
        Object::new()
            .set("topic", &self.topic)
            .set("says", &self.says)
            .set("programs", self.programs.iter().map(shown).collect::<Json>())
            .set("also", &self.also)
            .set("more", &self.more)
    }
}

fn contents(shelf: &Shelf) -> Page {
    let titles: String = (1..=LESSONS.len()).map(|n| format!("{n:>4}  {}\n", title(n))).collect();
    let of: Vec<&str> = words().collect();
    let libraries: Vec<&str> = shelf.libraries().collect();
    let says = format!(
        "Ten lessons, each a small program that runs: `spec-lang explain 1`\n\n{titles}\nWords of the language: \
         `spec-lang explain law`\n\n{}\n\nLibraries, each with its words: `spec-lang explain errors`\n\n{}\n",
        lines_of(&of),
        lines_of(&libraries)
    );
    Page::new("spec-lang", says)
        .and("`explain E-NAME-UNKNOWN`: a code of a message; `explain codes` lists them")
        .and("`explain language`: the ten lessons in one go")
}

/// Words side by side, as many in a line as fit.
fn lines_of(words: &[&str]) -> String {
    let mut lines = vec![String::from(" ")];
    for word in words {
        if lines.last().is_some_and(|l| l.len() + word.len() > 100) {
            lines.push(String::from(" "));
        }
        if let Some(line) = lines.last_mut() {
            line.push(' ');
            line.push_str(word);
        }
    }
    lines.join("\n")
}

fn language() -> Page {
    let start = "The language in ten programs, each complete. A comment says what is new in it. Two of them are red on \
                 purpose: a line that ends in `//~ CODE` gets that code.";
    let page = (1..=LESSONS.len()).fold(Page::new(LANGUAGE, start), |page, n| {
        let (file, text) = LESSONS[n - 1];
        page.shows(file, text, None)
    });
    page.and("`explain Map`, `explain law`, `explain @guard`: one word, with a program")
}

/// The first line of a lesson says its number and what it is about.
fn title(n: usize) -> &'static str {
    let first = LESSONS[n - 1].1.lines().next().unwrap_or("");
    first.split_once(". ").map_or(first, |(_, title)| title)
}

fn lesson_page(n: usize) -> Page {
    let (file, text) = LESSONS[n - 1];
    let page = Page::new(&n.to_string(), title(n)).shows(file, text, None);
    let page = page.and(format!("to try it: `spec-lang explain {n} --write`, then `spec-lang test {file}`"));
    if n < LESSONS.len() { page.and(format!("next: `spec-lang explain {}`, {}", n + 1, title(n + 1))) } else { page }
}

/// The file of a lesson and its text.
pub fn lesson_file(topic: &str) -> Option<(&'static str, &'static str)> {
    let n = topic.parse::<usize>().ok()?;
    LESSONS.get(n.checked_sub(1)?).copied()
}

/// A row of the registry.
struct Row {
    code: &'static str,
    /// What people mostly meet it by, in a sentence.
    means: &'static str,
    /// What gets it besides.
    also: Vec<&'static str>,
    /// Whether the toolchain has it, and no design alone.
    raised: bool,
}

fn rows() -> impl Iterator<Item = Row> {
    let mut raised = true;
    CODES.lines().filter_map(move |line| {
        raised &= line != "## Reserved";
        let (code, rest) = line.strip_prefix("| `")?.split_once("` | ")?;
        let mut parts = rest.split(" | ").next().unwrap_or(rest).split("<br>");
        Some(Row { code, means: parts.next().unwrap_or_default(), also: parts.collect(), raised })
    })
}

fn codes() -> Page {
    let all: String = rows().filter(|r| r.raised).map(|r| format!("  {:<21} {}\n", r.code, r.means)).collect();
    Page::new(ALL_CODES, all)
}

fn of_code(row: &Row, wanted: Option<&str>) -> Result<Page, String> {
    let code = row.code;
    let mut page = Page::new(code, row.means);
    page.also = row.also.iter().map(|part| part.to_string()).collect();
    if !row.raised {
        return Ok(page.and("the design has this code; this toolchain reports it nowhere yet"));
    }
    let mut cases: Vec<&Case> = GOLDEN.iter().filter(|c| c.name.split('/').next() == Some(code)).collect();
    let called = |c: &Case| c.name.split('/').nth(1).unwrap_or("");
    let size = |c: &Case| c.files.iter().map(|(_, text)| text.len()).sum::<usize>();
    cases.sort_by_key(|c| (called(c) != USUAL, c.files.len(), size(c)));
    let names: Vec<&str> = cases.iter().map(|c| called(c)).collect();
    let case = match wanted {
        None => cases.first(),
        Some(name) => Some(
            cases
                .iter()
                .find(|c| called(c) == name)
                .ok_or_else(|| format!("no program of `{code}` is called `{name}`: one of {}", names.join(", ")))?,
        ),
    };
    page = match case {
        Some(case) => page.shows("wrong", &case.source(), case.answer(code)),
        None if code == "E-UNSUPPORTED" => {
            page.and("no form of the language gets it: the program is well, and another target or check may do it")
        }
        None => page.and("no program is known that gets it: it would show a defect of this toolchain"),
    };
    if let Some(lesson) = case.and_then(|case| lesson(case.name)).or_else(|| lesson(code)) {
        page = page.shows("right", lesson.form, None).and(format!("card: {}", unescaped(lesson.card)));
        page = lesson.besides().fold(page, Page::and);
    }
    let others: Vec<&str> = names.into_iter().filter(|n| case.is_none_or(|c| called(c) != *n)).collect();
    if let Some(first) = others.first() {
        page =
            page.and(format!("more programs that get it: {} (`spec-lang explain {code}/{first}`)", others.join(", ")));
    }
    Ok(page)
}

/// A line of a table of the card, without what keeps its bars from ending a cell.
fn unescaped(card: &str) -> String {
    card.replace("\\|", "|")
}

fn of_word(topic: &str) -> Option<Page> {
    if let Some(lesson) = word(topic) {
        let mut page = Page::new(topic, unescaped(lesson.card)).shows("for example", lesson.form, None);
        let uses = |text: &str| code_of(text).any(|w| w == topic.trim_start_matches('@'));
        let in_lessons: Vec<String> =
            (1..).zip(&LESSONS).filter(|(_, (_, text))| uses(text)).map(|(n, _)| n.to_string()).collect();
        if let Some(first) = in_lessons.first() {
            page = page.and(format!("in the lessons {}: `spec-lang explain {first}`", in_lessons.join(", ")));
        }
        page = lesson.besides().fold(page, Page::and);
        if topic == "hole" || topic == "?" {
            page = page.and("short bodies that pass every check: `spec-lang fill`");
        }
        return Some(page);
    }
    None
}

/// What the card has and the toolchain refuses has a program that shows so.
fn refused(topic: &str) -> Option<Page> {
    let bare = topic.trim_start_matches('@').trim_end_matches("()");
    let refused =
        ["kind", "note", "type", "core", "trigger", "body"].map(|form| format!("/{form}-{}", bare.to_lowercase()));
    let case = GOLDEN.iter().find(|c| refused.iter().any(|end| c.name.ends_with(end.as_str())))?;
    let code = case.name.split('/').next()?;
    let says = match code {
        "E-RESERVED" => format!("`{topic}` is not part of 1.0: the name is kept for a later version"),
        _ => format!("`{topic}` is of the language, and this toolchain does not have it yet"),
    };
    Some(Page::new(topic, says).shows("refused", &case.source(), case.answer(code)))
}

/// The words of a program, its comments left out.
fn code_of(text: &str) -> impl Iterator<Item = &str> {
    lines_of_code(text).flat_map(|l| l.split(|c: char| !(c.is_alphanumeric() || c == '_')))
}

fn lines_of_code(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(|l| l.split("//").next().unwrap_or(""))
}

impl Case {
    /// Its files as somebody reads them: without the marks of the test, the request of an edit too.
    fn source(&self) -> String {
        let files: Vec<_> = self.files.iter().filter(|(path, _)| *path != FLAGS).collect();
        let one = |(path, text): &&(&str, &str)| {
            let text = unmarked(text);
            if files.len() == 1 { text } else { format!("// {path}\n{text}") }
        };
        files.iter().map(one).collect::<Vec<_>>().join("\n")
    }

    fn file(&self, name: &str) -> Option<&'static str> {
        self.files.iter().find(|(path, _)| *path == name).map(|(_, text)| *text)
    }

    /// The first thing the toolchain says of it with this code.
    fn answer(&self, code: &str) -> Option<String> {
        // An edit answers a request, and no text of a program.
        if self.file("edit.json").is_some() {
            return None;
        }
        let texts = self.files.iter().filter(|(path, _)| path.ends_with(".slg"));
        let (project, libs) = texts.partition::<Vec<_>, _>(|(path, _)| !path.starts_with("libs/"));
        let texts: Texts = project
            .iter()
            .map(|(path, text)| (PathBuf::from(path.strip_prefix("src/").unwrap_or(path)), unmarked(text)))
            .collect();
        let mut path = LibPath::bundled();
        path.dirs.extend((!libs.is_empty()).then(|| PathBuf::from("libs")));
        path.files = libs.iter().map(|(path, text)| (PathBuf::from(path), unmarked(text))).collect();
        let project = Project::of_texts(texts, path);
        if self.file(FLAGS).is_some() {
            said_of_proofs(&project, code, self.file(Ledger::FILE))
        } else {
            said(&project, code)
        }
    }
}

/// The first thing the toolchain says of a program of one file with this code.
fn said_of_text(text: &str, code: &str) -> Option<String> {
    let texts = Texts::from_iter([(PathBuf::from("main.slg"), text.to_string())]);
    said(&Project::of_texts(texts, LibPath::bundled()), code)
}

/// What `prove` says of a program, and of the evidence `kept` beside it.
fn said_of_proofs(project: &Project, code: &str, kept: Option<&str>) -> Option<String> {
    let loaded = project.check(&Overlay::new()).ok()?;
    let mut proved = prove::prove(&loaded, &[], prove::Options::default()).ok()?;
    let why = proved.ledger.as_ref().zip(kept).and_then(|(ledger, kept)| prove::differs(kept, ledger));
    proved.errors.extend(why.map(|why| prove::stale(Path::new(Ledger::FILE), why)));
    Some(proved.errors.iter().find(|d| d.code == code)?.human(&loaded.program.prog.sources).trim_end().to_string())
}

fn said(project: &Project, code: &str) -> Option<String> {
    let first = |all: &[Diag], sources: &SourceMap| {
        Some(all.iter().find(|d| d.code == code)?.human(sources).trim_end().to_string())
    };
    let loaded = match project.check(&Overlay::new()) {
        Ok(loaded) => loaded,
        Err(stopped) => return first(stopped.errors(), stopped.sources()),
    };
    let mut suite = Suite::of(loaded, false);
    let config = Config::default();
    let mut tested = suite.run_some(&test::all(&suite.loaded), config, &Store::Off);
    suite.explain(project, &mut tested, config, &Store::Off, Some(&|| false));
    let found: Vec<Diag> = tested.report.checks.into_iter().filter_map(|c| c.diag).chain(suite.warnings).collect();
    first(&found, &suite.loaded.program.prog.sources)
}

/// A text without the marks `//~ CODE` that say where the test wants what.
fn unmarked(text: &str) -> String {
    text.lines().map(|l| format!("{}\n", l.split("//~").next().unwrap_or(l).trim_end())).collect()
}
