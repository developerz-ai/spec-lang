//! The hash of a library: everything a word of it may mean.

use crate::Hash;
use spec_lang_ir::{Library, Program};
use spec_lang_syntax::FileId;
use std::path::Path;

/// Over the texts of the library's files, name then text, in the order they were read.
pub(crate) fn library_hash(p: &Program, lib: &Library) -> Hash {
    let dir = Path::new(&lib.dir);
    let files = (0..).map_while(|i| p.sources.get(FileId(i))).filter(|f| Path::new(&f.path).parent() == Some(dir));
    let parts = files.flat_map(|f| {
        let name = Path::new(&f.path).file_name().unwrap_or_default().as_encoded_bytes();
        [name, f.text.as_bytes()]
    });
    Hash::of(parts)
}
