//! What a release kept (`src/kept/`) is read by every later one of its major version.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ledger::{Ledger, Lock};
use std::path::Path;

#[test]
fn the_lock_file_and_the_ledger_of_every_release_are_read() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kept");
    let dirs = std::fs::read_dir(kept).unwrap().map(|e| e.unwrap().path()).filter(|dir| dir.is_dir());
    let mut read = 0;
    for dir in dirs {
        let text = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap();
        let anew = "a reader of this format has to stay; before 1.0, `bun scripts/release/keep.ts` writes it anew";
        let lock = Lock::read(&text(Lock::FILE)).unwrap_or_else(|why| panic!("{}: {why}: {anew}", dir.display()));
        let ledger = Ledger::read(&text(Ledger::FILE)).unwrap_or_else(|why| panic!("{}: {why}: {anew}", dir.display()));
        assert!(!lock.moves.is_empty() && ledger.rows.values().any(|row| !row.trusts.is_empty()), "{}", dir.display());
        read += 1;
    }
    assert!(read > 0, "src/kept has no release");
}
