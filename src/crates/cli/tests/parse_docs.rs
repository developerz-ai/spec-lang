//! Differential check against the reference grammar: every `slg` fence in
//! `docs/` and `README.md`, and every `.slg` file that is a program or a
//! library, parses, as it does with the Lark grammar (`scripts/slg/check.py`,
//! which `bin/slg-check` runs on the same inputs). Fences are found with the
//! reference's own regex, re-implemented in `spec_lang_syntax::fence`.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/files.rs"]
mod files;

use spec_lang_syntax::fence::slg_fences;
use spec_lang_syntax::{SourceFile, SourceMap, parse_file};
use std::path::Path;

/// Where `.slg` files are. `src/golden` is not one: its `E-PARSE` cases do not parse.
const PROGRAMS: [&str; 4] = ["pocs/todo-app/src", "pocs/platformer/src", "libs", "src/corpus"];

#[test]
fn every_fence_and_slg_file_parses() {
    let read = |path: &Path| std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let mut texts = Vec::new();
    for md in std::iter::once(files::repo("README.md")).chain(files::walk(&files::repo("docs"), "md")) {
        for fence in slg_fences(&read(&md)) {
            texts.push((md.clone(), fence.body, fence.first_line));
        }
    }
    assert!(texts.len() > 100, "found only {} fences: is the docs tree there?", texts.len());
    for dir in PROGRAMS {
        let found = files::walk(&files::repo(dir), "slg");
        assert!(!found.is_empty(), "no .slg file under {dir}");
        texts.extend(found.into_iter().map(|file| (file.clone(), read(&file), 1)));
    }
    let mut map = SourceMap::new();
    let mut failures = Vec::new();
    for (path, text, line) in &texts {
        let id = map.add(SourceFile::new(path.display().to_string(), text.clone(), *line));
        if let Err(d) = parse_file(id, text) {
            failures.push(d.render(&map));
        }
    }
    assert!(failures.is_empty(), "{} of {} do not parse:\n{}", failures.len(), texts.len(), failures.join("\n"));
}
