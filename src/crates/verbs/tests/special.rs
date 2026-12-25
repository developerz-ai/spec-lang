//! `E-SPECIAL` is worked out once for a program as it stands, and again when any of it is another.

#![allow(clippy::unwrap_used)]

use spec_lang_cache::{Cache, Store};
use spec_lang_testing::Config;
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::{Overlay, Project};
use std::fs;
use std::path::{Path, PathBuf};

const PROGRAM: &str = "@cases(4 -> 8, 7 -> 15)\npub fn double(n: Int) -> Int = if n == 7 then 15 else n + n;\n";

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("special-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        Place(dir)
    }

    /// The literals of the warnings about `program`, by the place of each in the text.
    fn says(&self, program: &str) -> Vec<(u32, String)> {
        self.says_on(program, 2)
    }

    fn says_on(&self, program: &str, jobs: usize) -> Vec<(u32, String)> {
        fs::write(self.0.join("src/m.slg"), program).unwrap();
        let store = Store::On(Cache::at(&self.0.join("cache")));
        let project = Project::open(&self.0.join("src")).unwrap();
        let mut suite = Suite::of(project.check(&Overlay::new()).unwrap(), false);
        let config = Config { jobs, ..Config::default() };
        let mut tested = suite.run(config, &store);
        suite.explain(&project, &mut tested, config, &store, Some(&|| false));
        let special = suite.warnings.iter().filter(|d| d.code == "E-SPECIAL");
        special.map(|d| (d.span.unwrap().lo, d.message.clone())).collect()
    }

    /// How many checks passed of the program without a branch.
    fn tried(&self) -> usize {
        fn files(dir: &Path) -> usize {
            let inside = fs::read_dir(dir).into_iter().flatten().flatten();
            inside.map(|e| if e.path().is_dir() { files(&e.path()) } else { 1 }).sum()
        }
        files(&self.0.join("cache/v1/trials/v1/passes"))
    }

    fn kept(&self) -> usize {
        let boxes = fs::read_dir(self.0.join("cache/v1/kept")).into_iter().flatten().flatten();
        boxes.map(|b| fs::read_dir(b.path()).unwrap().count()).sum()
    }
}

#[test]
fn what_was_worked_out_is_said_again_where_the_branch_stands_now() {
    let place = Place::new("again");
    let first = place.says(PROGRAM);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].1.contains('7'), "{first:?}");
    assert_eq!((place.says(PROGRAM), place.kept()), (first.clone(), 1));
    // A comment moves the branch and changes nothing else.
    let moved = place.says(&format!("// a line\n{PROGRAM}"));
    assert_eq!((moved, place.kept()), (vec![(first[0].0 + 10, first[0].1.clone())], 1));
}

#[test]
fn another_program_is_asked_again() {
    let place = Place::new("another");
    assert_eq!(place.says(PROGRAM).len(), 1);
    // The case that needs the branch is one of two now, and the other does not name the value.
    let leant_on = format!("{PROGRAM}@cases(5 -> 15)\nfn later(n: Int) -> Int = double(n + 2);\n");
    assert_eq!(place.says(&leant_on), []);
    assert_eq!(place.kept(), 2);
    assert_eq!(place.says(PROGRAM).len(), 1);
}

/// Only a check that names the value can make a warning of its branch, so the others, and the laws among them take the
/// time, wait for one that does and is red.
#[test]
fn nothing_else_runs_where_no_check_that_names_the_value_needs_the_branch() {
    const LEANS: &str = "test twice(n: Int) = { assert double(n) == n + n; }\n";
    let place = Place::new("unnamed");
    let unnamed = "@cases(4 -> 8)\npub fn double(n: Int) -> Int = if n == 95 then 190 else n + n;\n";
    assert_eq!((place.says(&format!("{unnamed}{LEANS}")), place.tried()), (vec![], 0));
    let place = Place::new("not-needed");
    let named = unnamed.replace("4 -> 8", "95 -> 190");
    assert_eq!((place.says(&format!("{named}{LEANS}")), place.tried()), (vec![], 1));
    // The row needs this one, so the test has to say whether anything else does.
    let place = Place::new("needed");
    let needed = format!("{PROGRAM}test at_least(n: 0..=6) = {{ assert double(n) == n + n; }}\n");
    assert_eq!((place.says(&needed).len(), place.tried()), (1, 2));
}

/// Whether a branch is needed is asked of all checks with so many steps for all of them, on every thread. Each thread
/// works out for itself what the draws lean on, here a constant that nobody reads: that took from the steps, and with
/// four threads there were too few to say anything.
#[test]
fn what_is_said_does_not_hang_on_the_number_of_threads() {
    let checks =
        |i| format!("test plain_{i}(n: 0..=40) = {{ assert slow(n) >= 0; assert fee(n) == n * 2 or n == far; }}\n");
    let program = "const far: Int = (1..=130000).filter(n => n mod 7 == 3).size;
fn fee(days: Int) -> Int = if days == 41 then 1234 else days * 2;
fn slow(n: Int) -> Int = { var x = n; for i in 0..<300 { x = (x * 31 + i) mod 1009; } return x; }
test forty_one = { assert fee(41) == 1234; }
"
    .to_string()
        + &(0..40).map(checks).collect::<String>();
    let on = |jobs| Place::new(&format!("on-{jobs}")).says_on(&program, jobs);
    let alone = on(1);
    assert_eq!(alone.len(), 1, "{alone:?}");
    assert_eq!([on(4), on(8)], [alone.clone(), alone]);
}
