//! The mutation proof: small wrong edits to the todo program must make
//! `spec-lang test` fail. Each mutant is `pocs/todo-app/src` in memory with one
//! textual edit, checked and tested with the default seed and counts; the test
//! records which checks caught it.
//!
//! Mutants that are expected to survive are listed with the reason; a
//! survivor not on that list, or a listed one that starts being caught,
//! fails this test so the list stays true.
//!
//! Run with `--nocapture` to see the table.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/files.rs"]
mod files;
#[path = "support/pool.rs"]
mod pool;

use spec_lang_testing::{Config, Status, run_all};

/// A module as `load_sources` takes it: name, path for messages, text.
type Source = (String, String, String);

struct Mutant {
    name: &'static str,
    file: &'static str,
    from: &'static str,
    to: &'static str,
    /// Why no test or law can see it, if none can.
    survives: Option<&'static str>,
}

const MUTANTS: &[Mutant] = &[
    Mutant {
        name: "next_no is not advanced",
        file: "todo/board.slg",
        from: "next_no = no + 1;",
        to: "next_no = no;",
        survives: None,
    },
    Mutant {
        name: "done's guards swapped",
        file: "todo/board.slg",
        from: "@guard(no in tasks else NoTask, tasks[no].status == Open else AlreadyDone)",
        to: "@guard(tasks[no].status == Open else AlreadyDone, no in tasks else NoTask)",
        survives: None,
    },
    Mutant {
        name: "list shows done tasks",
        file: "todo/board.slg",
        from: "(all or t.status == Open)",
        to: "(all or true)",
        survives: None,
    },
    Mutant {
        name: "clear removes nothing",
        file: "todo/board.slg",
        from: "for t in gone { tasks.remove(t.no); }",
        to: "for t in gone { }",
        survives: None,
    },
    Mutant {
        name: "reopen guard checks Open",
        file: "todo/board.slg",
        from: "tasks[no].status == Done else NotDone",
        to: "tasks[no].status == Open else NotDone",
        survives: None,
    },
    Mutant {
        name: "done sets Open",
        file: "todo/board.slg",
        from: "tasks[no].status = Done;",
        to: "tasks[no].status = Open;",
        survives: None,
    },
    Mutant {
        name: "rename keeps the old title",
        file: "todo/board.slg",
        from: "tasks[no].title = title;",
        // `tasks[no].title = tasks[no].title;` is refused before any check runs.
        to: "tasks[no].title = \"{tasks[no].title}\";",
        survives: None,
    },
    Mutant {
        name: "remove has no guard",
        file: "todo/board.slg",
        from: "@guard(no in tasks else NoTask)\npub rule remove",
        to: "pub rule remove",
        survives: None,
    },
    Mutant {
        name: "remove removes nothing",
        file: "todo/board.slg",
        from: "  tasks.remove(no);\n",
        to: "",
        survives: None,
    },
    Mutant {
        name: "stats counts all as done",
        file: "todo/board.slg",
        from: "{tasks.size - open} done",
        to: "{tasks.size} done",
        survives: None,
    },
    Mutant {
        name: "no tag filter matches nothing",
        file: "todo/board.slg",
        from: "none => true;",
        to: "none => false;",
        survives: None,
    },
    Mutant {
        name: "rank by number first",
        file: "todo/render.slg",
        from: "(urgency(t.priority), t.no)",
        to: "(t.no, urgency(t.priority))",
        survives: None,
    },
    Mutant {
        name: "high badge misspelt",
        file: "todo/render.slg",
        from: "High => \" !high\";",
        to: "High => \" !hi\";",
        survives: None,
    },
    Mutant { name: "tags allow _ not -", file: "todo/model.slg", from: "it == 45", to: "it == 95", survives: None },
    Mutant {
        name: "titles up to 2000 code points",
        file: "todo/model.slg",
        from: "t.size <= 200",
        to: "t.size <= 2000",
        survives: Some(
            "no case or test says that a title of 201 code points is refused; a generated one is what the claim itself allows",
        ),
    },
    Mutant {
        name: "add ignores its priority",
        file: "todo/board.slg",
        from: "priority: priority, tags: tags",
        to: "priority: Normal, tags: tags",
        survives: Some(
            "every scenario that reads a priority sets it through @given, and no law relates add's arguments to the stored task",
        ),
    },
];

/// The modules of `pocs/todo-app/src`.
fn todo() -> Vec<Source> {
    let dir = files::repo("pocs/todo-app/src");
    files::walk(&dir, "slg")
        .iter()
        .map(|file| {
            let path = file.strip_prefix(&dir).unwrap().display().to_string();
            let module = path.trim_end_matches(".slg").replace('/', ".");
            (module, path, std::fs::read_to_string(file).unwrap())
        })
        .collect()
}

impl Mutant {
    fn apply(&self, sources: &[Source]) -> Vec<Source> {
        let mut out = sources.to_vec();
        let (_, _, text) = out.iter_mut().find(|(_, path, _)| path == self.file).unwrap();
        assert_eq!(text.matches(self.from).count(), 1, "{}: `{}` must occur once", self.name, self.from);
        *text = text.replace(self.from, self.to);
        out
    }
}

/// The checks of the program that are not green. It must reach them: an edit the check stage refuses proves nothing
/// about the tests.
fn caught_by(sources: Vec<Source>) -> Vec<String> {
    let prog = spec_lang_ir::load_sources(sources).unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(prog).unwrap_or_else(|f| panic!("{:?}", f.errors));
    run_all(&program, Config { jobs: 1, ..Config::default() })
        .checks
        .iter()
        .filter(|c| c.status != Status::Pass)
        .map(|c| format!("{} {}", c.kind.as_str(), c.decl))
        .collect()
}

/// A half of them in a test each, so that two machines can share them.
fn every_mutant_is_caught_or_listed(mutants: &[Mutant]) {
    let sources = todo();
    let programs: Vec<Vec<Source>> =
        std::iter::once(sources.clone()).chain(mutants.iter().map(|m| m.apply(&sources))).collect();
    let mut caught = pool::map(&programs, |p| caught_by(p.clone())).into_iter();
    assert_eq!(caught.next(), Some(Vec::new()), "the unmutated program must be green");

    let mut wrong = Vec::new();
    eprintln!("\n| mutant | caught by |\n|---|---|");
    for (m, by) in mutants.iter().zip(caught) {
        let survived = by.is_empty();
        let fate = if survived { format!("SURVIVED: {}", m.survives.unwrap_or("unexplained")) } else { by.join(", ") };
        eprintln!("| {} | {fate} |", m.name);
        if survived != m.survives.is_some() {
            wrong.push(m.name);
        }
    }
    assert!(wrong.is_empty(), "mutants whose fate differs from the list: {wrong:?}");
}

#[test]
fn every_mutant_is_caught_or_listed_1() {
    every_mutant_is_caught_or_listed(&MUTANTS[..MUTANTS.len() / 2]);
}

#[test]
fn every_mutant_is_caught_or_listed_2() {
    every_mutant_is_caught_or_listed(&MUTANTS[MUTANTS.len() / 2..]);
}
