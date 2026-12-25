//! The names of the checks: those `view` lists are those `test` runs.

#![allow(clippy::unwrap_used)]

use spec_lang_cache::Store;
use spec_lang_testing::{Config, plan};
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::view::{Answer, Question, answer};
use spec_lang_verbs::{Overlay, Project, checks};
use std::path::{Path, PathBuf};

fn programs() -> Vec<PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    all.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|p| repo.join(p)));
    all.sort();
    assert!(all.len() > 200, "found only {} programs", all.len());
    all
}

#[test]
fn a_check_has_one_name_and_one_kind_run_or_not() {
    let config = Config { runs: 1, traces: 1, steps: 1, ..Config::default() };
    let mut total = 0;
    for dir in programs() {
        let suite = Suite::of(Project::open(&dir).unwrap().check(&Overlay::new()).unwrap(), false);
        let report = suite.run(config, &Store::Off).report;
        let p = &suite.loaded.program.prog;
        let listed: Vec<_> = plan(p).into_iter().flat_map(|d| checks::of(p, d)).collect();
        let ran: Vec<_> = report.checks.iter().map(|c| (c.name.clone(), c.kind)).collect();
        assert_eq!(listed.iter().map(|c| (c.name.clone(), c.kind)).collect::<Vec<_>>(), ran, "{}", dir.display());
        for (c, ran) in listed.iter().zip(&report.checks) {
            assert_eq!(c.row.as_ref().unwrap_or(&ran.label), &ran.label, "{}", c.name);
        }
        total += ran.len();
    }
    assert!(total > 300, "{total} checks");
}

#[test]
fn a_card_lists_the_checks_that_reach_the_declaration() {
    let todo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs/todo-app/src");
    let loaded = Project::open(&todo).unwrap().load(&Overlay::new()).unwrap();
    let ask = |name: &str| answer(&loaded, &Question::Decl(name.into()));
    let Ok(Answer::Card(card)) = ask("board.reopen") else { unreachable!("one rule has this name") };
    let names: Vec<&str> = card.checks.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"todo.tests.scenarios.done_and_reopen_move_once"), "{names:?}");
    assert!(!names.contains(&"todo.laws.next_only_grows"), "{names:?}");
    assert!(names.len() < card.of);
    assert_eq!(ask("nowhere"), Err("`nowhere` names nothing in this program".into()));
}
