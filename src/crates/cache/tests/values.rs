//! The values that the check stage works out, known from an earlier program: a change of anything they are made from is
//! seen, and a program without an initial world stays one.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run, values};
use spec_lang_check::check_forms;
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_sources;
use spec_lang_testing::{Config, checks};
use spec_lang_types::{Checked, infer_and_settle};
use std::path::Path;

fn store(name: &str) -> Store {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("values-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    Store::On(Cache::at(&dir))
}

/// What passes, or the codes of what is wrong.
fn checked(text: &str, store: &Store) -> Result<(Checked, Index), Vec<&'static str>> {
    let mut p =
        load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let types = infer_and_settle(&mut p);
    let p = check_forms(p, types).unwrap_or_else(|e| panic!("{:?}", e.errors));
    let index = Index::of(&p.prog, &Moves::default());
    match values(p, &index, store) {
        Ok(p) => Ok((p, index)),
        Err(failure) => Err(failure.errors.iter().map(|d| d.code).collect()),
    }
}

/// Each time one word is another, in a declaration that a value leans on.
#[test]
fn a_change_far_from_a_value_is_seen() {
    let of = |most: &str, twice: &str| {
        format!(
            "type Small = Int where self <= {most};
            fn double(i: Int) -> Int = {twice};
            const four: Small = double(2);
            state n: Small = double(2);
            fn next(by: Small = double(2)) -> Int = by + 1;
            type Step(by: Small = double(2));"
        )
    };
    let store = store("far");
    for _ in 0..2 {
        assert!(checked(&of("4", "i + i"), &store).is_ok());
        assert_eq!(checked(&of("3", "i + i"), &store).err(), Some(vec!["E-CLAIM"]), "the type");
        assert!(checked(&of("4", "i + i"), &store).is_ok());
        assert_eq!(checked(&of("4", "i + i + 1"), &store).err(), Some(vec!["E-CLAIM"]), "the `fn`");
    }
}

/// Its initial world is made by a `foreign` body, so no check of it passes, whoever asks for the how manieth time.
#[test]
fn a_program_that_does_not_start_is_known_as_one() {
    let text = "fn far() -> Int = foreign c \"f\";
        state n: Int = far();
        @cases(1 -> 1)
        fn same(x: Int) -> Int = x;";
    let store = store("foreign");
    let said = |_| {
        let (p, index) = checked(text, &store).unwrap();
        let tested = run(&p, &index, &checks(&p.prog), Config::default(), &store);
        assert_eq!(tested.cost.cached, 0);
        tested.report.checks.iter().map(|c| format!("{:?} {:?}", c.status, c.diag)).collect::<Vec<_>>()
    };
    let [first, second] = [0, 1].map(said);
    assert_eq!(first, second);
}
