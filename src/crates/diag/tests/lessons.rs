//! Families and lessons against what they speak of: the registry, the design and the toolchain.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_diag::{CODES, Lesson, family, lesson, word, words};
use std::collections::BTreeSet;
use std::path::Path;

fn doc(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/idea").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The parts of a line in back quotes.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('`').skip(1).step_by(2)
}

/// The first cell of each row of the tables in `text` that starts with a code.
fn first_cells(text: &str) -> BTreeSet<&str> {
    text.lines().filter(|l| l.starts_with("| `")).filter_map(|l| quoted(l).next()).collect()
}

#[test]
fn a_code_is_in_one_family_of_the_design_or_its_own() {
    let design = doc("07-agent-loop.md");
    let design = design.split_once("\n### Codes\n").unwrap().1.split_once("\n## ").unwrap().0;
    let known = first_cells(design);
    let codes = first_cells(CODES);
    assert!(known.len() > 15 && codes.len() > 40, "{known:?} {codes:?}");
    for code in &codes {
        let f = family(code);
        assert!(f == *code || known.contains(f), "{code} is in {f}, which 07-agent-loop.md does not list");
        assert_eq!(family(f), f, "the family of {code} is in another one");
    }
    // One text: `src/tests.rs` takes a literal that is a code for one the sources raise.
    let table = "F-LAW E-LAW, F-CASE E-CASE, F-TEST E-CASE, E-NAME-KIND E-NAME, E-KIND-UNKNOWN E-NAME, E-NOTE-ARG E-NOTE, \
                 E-NOTE-AMBIG E-NOTE-AMBIG, E-CLAIM E-TYPE, E-MATCH-DEAD E-TYPE, E-STATE-FOREIGN E-OWNER, \
                 E-DECL-CYCLE E-CYCLE, E-RUNTIME E-RUNTIME, W-LINT-WHY W-LINT-WHY";
    for row in table.split(", ") {
        let (code, want) = row.split_once(' ').unwrap();
        assert_eq!(family(code), want, "{code}");
    }
}

/// A row that holds nothing is a slip of the pen, or a code that went away.
#[test]
fn every_pattern_of_a_family_holds_a_code() {
    let codes = first_cells(CODES);
    let families = include_str!("../families.md");
    for pattern in families.lines().filter(|l| l.starts_with("| `")).flat_map(|l| quoted(l).skip(1)) {
        let holds = |code: &&str| pattern.strip_suffix('*').map_or(*code == pattern, |start| code.starts_with(start));
        assert!(codes.iter().any(holds), "families.md: `{pattern}` holds no code of codes.md");
    }
}

/// The codes `lessons.md` has a section for.
fn taught() -> Vec<Vec<&'static str>> {
    let text = include_str!("../lessons.md");
    let sections: Vec<Vec<&str>> =
        text.lines().filter_map(|l| l.strip_prefix("## ")).map(|l| quoted(l).collect()).collect();
    assert!(sections.len() > 15, "{sections:?}");
    sections
}

#[test]
fn a_lesson_quotes_the_card() {
    let card = doc("01-language-card.md");
    let registered = first_cells(CODES);
    let mut seen = BTreeSet::new();
    for code in taught().into_iter().flatten() {
        // `E-OPEN/retry-step`: of this program of the code alone.
        let (of, case) = code.split_once('/').map_or((code, None), |(of, _)| (of, Some(code)));
        assert!(registered.contains(of), "lessons.md teaches {code}, which is no code");
        let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden");
        assert!(case.is_none_or(|case| golden.join(case).is_dir()), "lessons.md teaches {code}, which is no program");
        assert!(seen.insert(code), "lessons.md teaches {code} twice");
        let l = lesson(code).unwrap_or_else(|| panic!("the section of {code} has no quote or no form"));
        assert!(card.contains(l.card), "{code}: the card does not say: {}", l.card);
    }
    assert_eq!(lesson("E-UNSUPPORTED"), None);
}

#[test]
fn a_word_quotes_the_card_and_its_form_uses_it() {
    let card = doc("01-language-card.md");
    let all: Vec<&str> = words().collect();
    assert!(all.len() > 60 && all.iter().collect::<BTreeSet<_>>().len() == all.len(), "{all:?}");
    // They name what a form shows and does not say.
    let names = [
        "range",
        "record",
        "sum",
        "claim",
        "property",
        "lambda",
        "interpolation",
        "module",
        "hole",
        "row",
        "subject",
        "world",
    ];
    for w in all {
        let l = word(w).unwrap_or_else(|| panic!("the section of {w} has no quote or no form"));
        assert!(card.contains(l.card), "{w}: the card does not say: {}", l.card);
        let shown = names.contains(&w) || l.form.contains(if w == "{}" { "{" } else { w });
        assert!(shown, "{w}: not in its form");
    }
    assert_eq!(word("lwa"), None);
}

/// By the table of the card, so that a note which is new there is one here too.
#[test]
fn every_core_note_of_the_card_is_a_word() {
    let card = doc("01-language-card.md");
    let table = card.split_once("\n## Core notes\n").unwrap().1.split_once("\n## ").unwrap().0;
    let first = table.lines().filter(|l| l.starts_with("| `@")).map(|l| l.split(" | ").next().unwrap());
    let notes: BTreeSet<&str> = first.flat_map(quoted).filter_map(|note| note.split('(').next()).collect();
    assert!(notes.len() > 20 && notes.contains("@allows"), "{notes:?}");
    let without: Vec<&&str> = notes.iter().filter(|note| word(note).is_none()).collect();
    assert!(without.is_empty(), "words.md has no section for {without:?}");
}

/// Every form, with the codes it must not get.
fn forms() -> Vec<(String, Vec<&'static str>, Lesson)> {
    let codes = taught().into_iter().map(|codes| (codes.join(" "), codes.clone(), lesson(codes[0]).unwrap()));
    let mut forms: Vec<(String, Vec<&str>, Lesson)> = codes.collect();
    for w in words() {
        let l = word(w).unwrap();
        if forms.last().is_none_or(|(_, _, before)| *before != l) {
            forms.push((w.to_string(), Vec::new(), l));
        }
    }
    forms
}

/// The form of a lesson runs green in the one layout, and does not raise what it is there to prevent.
#[test]
fn the_form_of_a_lesson_is_correct() {
    let mut wrong = Vec::new();
    for (name, codes, Lesson { form, .. }) in forms() {
        let laid_out = spec_lang_syntax::format(spec_lang_syntax::FileId(0), form);
        if laid_out != Ok(format!("{form}\n")) {
            wrong.push(format!("{name} is not laid out as `spec-lang fmt` does"));
        }
        let source = ("lesson".to_string(), "lesson.slg".to_string(), form.to_string());
        let prog = match spec_lang_ir::load_sources(vec![source]) {
            Ok(p) => p,
            Err(f) => {
                wrong.push(format!("{name} does not load:\n{}", f.render()));
                continue;
            }
        };
        let program = match spec_lang_check::check(prog) {
            Ok(program) => program,
            Err(f) => {
                wrong.extend(f.errors.iter().map(|d| format!("{name}:\n{}", d.human(&f.prog.sources))));
                continue;
            }
        };
        let mut found = spec_lang_check::lint(&program.prog, &program.typed);
        found.retain(|d| codes.iter().any(|code| code.split('/').next() == Some(d.code)));
        let report = spec_lang_testing::run_all(&program, spec_lang_testing::Config::default());
        assert!(!report.checks.is_empty(), "{name}: a form shows that it works by a check");
        found.extend(report.checks.into_iter().filter_map(|c| c.diag));
        wrong.extend(found.iter().map(|d| format!("{name}:\n{}", d.human(&program.prog.sources))));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
