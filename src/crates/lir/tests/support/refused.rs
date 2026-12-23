//! What a program says that the LIR must refuse: the line `lir <code>` of its `refused` (`scripts/corpus/README.md`).

use std::path::Path;

/// The code the LIR must refuse `program` with, `None` when it must take it.
pub fn by_the_lir(program: &Path) -> Option<String> {
    let file = program.join("refused");
    let text = if file.exists() { std::fs::read_to_string(file).unwrap() } else { String::new() };
    text.lines().find_map(|l| l.strip_prefix("lir ")).map(|code| code.trim().to_string())
}
