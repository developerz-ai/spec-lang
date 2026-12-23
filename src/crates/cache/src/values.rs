//! What the check stage works out of values, and what became of it the last time.

use crate::Store;
use spec_lang_check::{CheckFailure, check_values, valued};
use spec_lang_engine::Interp;
use spec_lang_ident::{Hash, Index};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Sha256};

/// [`check_values`] of a `program` that [`spec_lang_check::check_forms`] passes, unless it is known that they are right:
/// then nothing is evaluated. What is wrong is worked out each time, for its message points into the text.
pub fn values(program: Checked, index: &Index, store: &Store) -> Result<Checked, Box<CheckFailure>> {
    let key = key(&program, index);
    let from = [b"values".as_slice(), &key.0];
    if let Some(starts) = store.known(&from).as_ref().and_then(Json::as_bool) {
        Interp::tell_starts(&program, starts);
        return Ok(program);
    }
    let program = check_values(program)?;
    store.keep(&from, Interp::starts(&program));
    Ok(program)
}

/// Of all that they are worked out from. The declarations stand in the order of their tables, as in [`crate::Keys`]; the
/// text of a value can have the name of its type, so each counts with its name.
fn key(program: &Checked, index: &Index) -> Hash {
    let mut h = Sha256::new();
    for library in &program.prog.libraries {
        h.part(library.name.as_bytes());
        h.part(&library.hash);
    }
    h.part(b"");
    for d in index.reached(&valued(&program.prog)) {
        [d.id.as_bytes(), d.name.as_bytes(), &d.runs.0].into_iter().for_each(|part| h.part(part));
    }
    Hash(h.finish())
}
