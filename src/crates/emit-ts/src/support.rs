//! The checks' runner in a project: of its files those that the printed checks import, and those that these files
//! import. Only a program whose checks draw a `Time` has `draw-time.ts`, as with every `draw-*.ts`, only one with a law
//! over two traces has `pair.ts`, and only one in
//! which something waits or falls due has `waiting.ts` and what that takes.

use crate::runtime::need;
use spec_lang_emit::Project;
use std::collections::BTreeSet;

const DIR: &str = "test/support";

const FILES: &[(&str, &str)] = &[
    ("bare.ts", include_str!("../runtime/test/support/bare.ts")),
    ("checks.ts", include_str!("../runtime/test/support/checks.ts")),
    ("claims.ts", include_str!("../runtime/test/support/claims.ts")),
    ("close.ts", include_str!("../runtime/test/support/close.ts")),
    ("digest.ts", include_str!("../runtime/test/support/digest.ts")),
    ("draw-bytes.ts", include_str!("../runtime/test/support/draw-bytes.ts")),
    ("draw-date.ts", include_str!("../runtime/test/support/draw-date.ts")),
    ("draw-decimal.ts", include_str!("../runtime/test/support/draw-decimal.ts")),
    ("draw-float.ts", include_str!("../runtime/test/support/draw-float.ts")),
    ("draw-layout.ts", include_str!("../runtime/test/support/draw-layout.ts")),
    ("draw-pattern.ts", include_str!("../runtime/test/support/draw-pattern.ts")),
    ("draw-text.ts", include_str!("../runtime/test/support/draw-text.ts")),
    ("draw-time.ts", include_str!("../runtime/test/support/draw-time.ts")),
    ("draw-url.ts", include_str!("../runtime/test/support/draw-url.ts")),
    ("draw-word.ts", include_str!("../runtime/test/support/draw-word.ts")),
    ("ends.ts", include_str!("../runtime/test/support/ends.ts")),
    ("faults.ts", include_str!("../runtime/test/support/faults.ts")),
    ("generate.ts", include_str!("../runtime/test/support/generate.ts")),
    ("laws.ts", include_str!("../runtime/test/support/laws.ts")),
    ("owned.ts", include_str!("../runtime/test/support/owned.ts")),
    ("pair-world.ts", include_str!("../runtime/test/support/pair-world.ts")),
    ("pair.ts", include_str!("../runtime/test/support/pair.ts")),
    ("rng.ts", include_str!("../runtime/test/support/rng.ts")),
    ("run.ts", include_str!("../runtime/test/support/run.ts")),
    ("seen.ts", include_str!("../runtime/test/support/seen.ts")),
    ("trace.ts", include_str!("../runtime/test/support/trace.ts")),
    ("waiting.ts", include_str!("../runtime/test/support/waiting.ts")),
    ("world.ts", include_str!("../runtime/test/support/world.ts")),
];

/// Adds the files of the runner that the project's checks need.
pub fn add(project: &mut Project) {
    let mut needed = BTreeSet::new();
    for file in project.files().filter(|f| f.path.ends_with(".ts")) {
        let text = String::from_utf8_lossy(&file.bytes);
        for name in text.lines().filter_map(imported) {
            let known = FILES.iter().map(|(file, _)| *file).filter(|file| *file == name);
            known.for_each(|file| need(FILES, file, &mut needed));
        }
    }
    for (file, text) in FILES.iter().filter(|(file, _)| needed.contains(file)) {
        project.text(format!("{DIR}/{file}"), *text);
    }
}

/// The runner's file a line of a printed file imports from: `... from "../support/checks.ts";`.
fn imported(line: &str) -> Option<&str> {
    line.split_once(" from \"")?.1.split_once("/support/")?.1.strip_suffix("\";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_has_the_files_its_checks_reach() {
        let files_for = |text: &str| {
            let mut project = Project::new();
            project.text("test/checks.ts", text);
            add(&mut project);
            let has = |name: &str| project.files().any(|f| f.path == format!("{DIR}/{name}"));
            FILES.iter().map(|(name, _)| *name).filter(|name| has(name)).collect::<Vec<_>>()
        };
        assert_eq!(files_for("import { Rng } from \"./support/rng.ts\";"), ["rng.ts"]);
        let runner = files_for("import type * as check from \"./support/checks.ts\";");
        assert!(runner.contains(&"laws.ts") && !runner.contains(&"draw-time.ts"), "{runner:?}");
        assert!(files_for("import { times } from \"./support/draw-time.ts\";").contains(&"seen.ts"));
    }

    /// The runner names no value of the runtime that only some programs hold: a program pays for its own numbers.
    #[test]
    fn a_project_has_no_decimals_for_its_runner_alone() {
        let runtime_for = |text: &str| {
            let mut project = Project::new();
            project.text("test/checks.ts", text);
            add(&mut project);
            crate::runtime::add(&mut project);
            project.files().map(|f| f.path.clone()).filter(|p| p.starts_with("src/runtime/")).collect::<Vec<_>>()
        };
        let plain = runtime_for("import type * as check from \"./support/checks.ts\";");
        for file in ["bounds.ts", "decimal.ts", "exact.ts", "float.ts", "unit.ts", "word.ts"] {
            assert!(!plain.contains(&format!("src/runtime/{file}")), "{file} is there");
        }
        let amounts = runtime_for("import { amounts } from \"./support/draw-decimal.ts\";");
        assert!(amounts.contains(&"src/runtime/exact.ts".to_string()), "{amounts:?}");
    }

    #[test]
    fn every_file_is_listed() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/runtime/test/support");
        let mut there: Vec<String> = std::fs::read_dir(dir)
            .expect("the runner")
            .map(|f| f.expect("a file").file_name().to_string_lossy().into_owned())
            .collect();
        there.sort();
        assert_eq!(FILES.iter().map(|(name, _)| *name).collect::<Vec<_>>(), there);
    }
}
