//! The runtime in a project: of its files, those the program, its checks and its libraries name something of, and those
//! these files import. A program without a `Float` has no `float.ts`.

use spec_lang_emit::Project;
use std::collections::BTreeSet;

/// The names files use the runtime's values and types under.
const NAME: &str = "rt";
const DIR: &str = "src/runtime";
/// Exports every other file.
const INDEX: &str = include_str!("../runtime/src/runtime/index.ts");

const FILES: &[(&str, &str)] = &[
    ("ahead.ts", include_str!("../runtime/src/runtime/ahead.ts")),
    ("array.ts", include_str!("../runtime/src/runtime/array.ts")),
    ("atomic.ts", include_str!("../runtime/src/runtime/atomic.ts")),
    ("attempt.ts", include_str!("../runtime/src/runtime/attempt.ts")),
    ("bounds.ts", include_str!("../runtime/src/runtime/bounds.ts")),
    ("bytes.ts", include_str!("../runtime/src/runtime/bytes.ts")),
    ("collections.ts", include_str!("../runtime/src/runtime/collections.ts")),
    ("contract.ts", include_str!("../runtime/src/runtime/contract.ts")),
    ("decimal.ts", include_str!("../runtime/src/runtime/decimal.ts")),
    ("exact.ts", include_str!("../runtime/src/runtime/exact.ts")),
    ("failure.ts", include_str!("../runtime/src/runtime/failure.ts")),
    ("float.ts", include_str!("../runtime/src/runtime/float.ts")),
    ("identity.ts", include_str!("../runtime/src/runtime/identity.ts")),
    ("int.ts", include_str!("../runtime/src/runtime/int.ts")),
    ("kernel.ts", include_str!("../runtime/src/runtime/kernel.ts")),
    ("live.ts", include_str!("../runtime/src/runtime/live.ts")),
    ("memo.ts", include_str!("../runtime/src/runtime/memo.ts")),
    ("pattern.ts", include_str!("../runtime/src/runtime/pattern.ts")),
    ("program.ts", include_str!("../runtime/src/runtime/program.ts")),
    ("rounding.ts", include_str!("../runtime/src/runtime/rounding.ts")),
    ("task.ts", include_str!("../runtime/src/runtime/task.ts")),
    ("text.ts", include_str!("../runtime/src/runtime/text.ts")),
    ("time.ts", include_str!("../runtime/src/runtime/time.ts")),
    ("types.ts", include_str!("../runtime/src/runtime/types.ts")),
    ("unit.ts", include_str!("../runtime/src/runtime/unit.ts")),
    ("values.ts", include_str!("../runtime/src/runtime/values.ts")),
    ("word.ts", include_str!("../runtime/src/runtime/word.ts")),
    ("world.ts", include_str!("../runtime/src/runtime/world.ts")),
];

/// Adds the files of the runtime that the project's other files need: the last step before it is finished.
pub fn add(project: &mut Project) {
    let mut named = BTreeSet::new();
    for file in project.files().filter(|f| f.path.ends_with(".ts")) {
        named.extend(names(&String::from_utf8_lossy(&file.bytes)).map(str::to_string));
    }
    let mut needed = BTreeSet::new();
    let declaring = FILES.iter().filter(|(_, text)| exports(text).any(|n| named.contains(n)));
    declaring.for_each(|(file, _)| need(FILES, file, &mut needed));

    for (file, text) in FILES.iter().filter(|(file, _)| needed.contains(file)) {
        project.text(format!("{DIR}/{file}"), *text);
    }
    let kept = |line: &&'static str| imported(line).is_none_or(|file| needed.contains(file));
    let index: String = INDEX.lines().filter(kept).flat_map(|line| [line, "\n"]).collect();
    project.text(format!("{DIR}/index.ts"), index);
}

/// The file of `files` and what it imports.
pub(crate) fn need(files: &'static [(&str, &str)], file: &'static str, needed: &mut BTreeSet<&'static str>) {
    if needed.insert(file) {
        let text = files.iter().find(|(name, _)| *name == file).map_or("", |(_, text)| text);
        text.lines().filter_map(imported).for_each(|file| need(files, file, needed));
    }
}

/// The file beside it that a line imports from or exports: `... from "./int.ts";`.
fn imported(line: &'static str) -> Option<&'static str> {
    line.split_once(" from \"./")?.1.strip_suffix("\";")
}

/// What a file of the runtime declares for others.
fn exports(text: &'static str) -> impl Iterator<Item = &'static str> {
    let declared = |line: &'static str| {
        let rest = line.strip_prefix("export ")?;
        let rest = rest.strip_prefix("abstract ").unwrap_or(rest);
        let (kind, rest) = rest.split_once(' ')?;
        ["class", "const", "function", "interface", "type"].contains(&kind).then(|| word(rest))
    };
    text.lines().filter_map(declared)
}

/// Every name read from the runtime in a file: `add` of `rt.add(a, b)`, also where the layout ends a line behind `rt`.
fn names(text: &str) -> impl Iterator<Item = &str> {
    let own = |(at, _): &(usize, &str)| !text[..*at].ends_with(is_part);
    let read = |(at, _): (usize, &str)| text[at + NAME.len()..].trim_start().strip_prefix('.').map(word);
    text.match_indices(NAME).filter(own).filter_map(read)
}

fn word(text: &str) -> &str {
    &text[..text.find(|c| !is_part(c)).unwrap_or(text.len())]
}

fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files a project gets whose one file holds this text.
    fn files_for(text: &str) -> Vec<&'static str> {
        let mut project = Project::new();
        project.text("src/m.ts", text);
        add(&mut project);
        let has = |name: &str| project.files().any(|f| f.path == format!("{DIR}/{name}"));
        FILES.iter().map(|(name, _)| *name).filter(|name| has(name)).collect()
    }

    #[test]
    fn a_project_has_the_files_its_names_reach() {
        assert_eq!(files_for("start.add(1n); xrt.float"), Vec::<&str>::new());
        assert_eq!(files_for("rt.stop(\"E-CLAIM\", \"\")"), ["failure.ts"]);
        assert_eq!(files_for("rt\n    .stop(\"E-CLAIM\", \"\")\n    .x"), ["failure.ts"]);
        let base = ["collections.ts", "failure.ts", "int.ts", "text.ts", "types.ts", "values.ts"];
        assert_eq!(files_for("rt.add(1n, 2n) + rt.none"), base);
        let float = files_for("rt.float");
        assert!(float.contains(&"rounding.ts") && !float.contains(&"exact.ts"), "{float:?}");
    }

    #[test]
    fn every_file_is_in_the_index_and_no_two_declare_one_name() {
        let listed: Vec<&str> = INDEX.lines().filter_map(imported).collect();
        assert_eq!(listed, FILES.iter().map(|(name, _)| *name).collect::<Vec<_>>());
        let mut all: Vec<&str> = FILES.iter().flat_map(|(_, text)| exports(text).collect::<BTreeSet<_>>()).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
