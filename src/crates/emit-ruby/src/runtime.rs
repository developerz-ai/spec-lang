//! The runtime in a project: what every program stands on, and of the rest the files that the program names something of
//! and those these files require. A program without a `Float` has no `float.rb`.

use spec_lang_emit::Project;
use std::collections::BTreeSet;

macro_rules! file {
    ($path:literal) => {
        ($path, include_str!(concat!("../prelude/lib/spec/", $path)))
    };
}

/// Requires every file; a project gets the lines of those it has.
const INDEX: &str = include_str!("../prelude/lib/spec.rb");

const BASE: &[(&str, &str)] = &[
    file!("errors.rb"),
    file!("values.rb"),
    file!("order.rb"),
    file!("show.rb"),
    file!("prims.rb"),
    file!("place.rb"),
    file!("types.rb"),
    file!("program.rb"),
    file!("machine.rb"),
    file!("testing.rb"),
    file!("testing/digest.rb"),
    file!("testing/rng.rb"),
    file!("testing/seen.rb"),
    file!("testing/generate.rb"),
    file!("testing/suite.rb"),
    file!("testing/law.rb"),
    file!("testing/runner.rb"),
];

/// A family of values: its file, and what a program names of it.
type Family = ((&'static str, &'static str), &'static [&'static str]);

const FAMILIES: &[Family] = &[
    (file!("scalar.rb"), &["Spec::Type.between", "Spec::Type.sized", "Spec::Type.outcome", "Spec::Type.interval"]),
    (file!("rounding.rb"), &["Spec::Rounding"]),
    (file!("word.rb"), &["Spec::Words", "Spec::Type.word"]),
    (file!("decimal.rb"), &["Spec::Type.decimal"]),
    (file!("exact.rb"), &["Spec::Exacts", "Spec.exact", "Spec::Type::EXACT"]),
    (file!("float.rb"), &["Spec::Floats", "Spec.float", "Spec::Type::FLOAT"]),
    (file!("bytes.rb"), &["Spec::Bytes", "Spec::Type::BYTES"]),
    (file!("time.rb"), &["Spec::Type::TIME", "Spec::Type::DATE"]),
    (file!("identity.rb"), &["Spec::Type.id", "Spec::Type::URL", "Spec::Type::TOKEN"]),
    (file!("unit.rb"), &["Spec::Type.measured", "Spec::Type.money"]),
    (file!("array.rb"), &["Spec::Arrays"]),
    (file!("interval.rb"), &["Spec::Interval", "Spec::Intervals"]),
    (file!("regex.rb"), &["Spec::Patterns", "Spec::Type::REGEX"]),
];

/// Adds the files of the runtime that the project's other files need: the last step before it is finished.
pub(crate) fn add(project: &mut Project) {
    let mut needed = BTreeSet::new();
    for file in project.files().filter(|f| f.path.ends_with(".rb")) {
        let text = String::from_utf8_lossy(&file.bytes);
        for ((family, _), given) in FAMILIES {
            if given.iter().any(|name| names(&text, name)) {
                need(family, &mut needed);
            }
        }
    }
    let has = |file: &str| FAMILIES.iter().all(|((family, _), _)| *family != file) || needed.contains(file);
    let index = INDEX.lines().filter(|line| required(line).is_none_or(&has)).flat_map(|line| [line, "\n"]);
    project.text("lib/spec.rb", index.collect::<String>());
    let families = FAMILIES.iter().map(|(file, _)| file).filter(|(file, _)| needed.contains(file));
    BASE.iter().chain(families).for_each(|(file, text)| project.text(format!("lib/spec/{file}"), *text));
}

/// The family and what its file requires.
fn need(file: &str, needed: &mut BTreeSet<&'static str>) {
    let Some(((name, text), _)) = FAMILIES.iter().find(|((name, _), _)| *name == file) else { return };
    if needed.insert(name) {
        text.lines().filter_map(required).for_each(|file| need(file, needed));
    }
}

/// The runtime's file a line requires.
fn required(line: &'static str) -> Option<&'static str> {
    let path = line.strip_prefix("require_relative \"")?.strip_suffix('"')?;
    let path = path.strip_prefix("spec/").unwrap_or(path);
    let all = BASE.iter().chain(FAMILIES.iter().map(|(file, _)| file)).map(|(file, _)| *file);
    all.into_iter().find(|file| file.strip_suffix(".rb") == Some(path))
}

/// Whether the text has the name whole: `Spec::Type.id` is no part of `Spec::Type.identity`.
fn names(text: &str, name: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| !text[at + name.len()..].starts_with(is_part))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The families a project gets whose one file holds this text.
    fn families_for(text: &str) -> Vec<&'static str> {
        let mut project = Project::new();
        project.text("lib/m.rb", text);
        add(&mut project);
        let has = |name: &str| project.files().any(|f| f.path == format!("lib/spec/{name}"));
        let index = project.files().find(|f| f.path == "lib/spec.rb").map(|f| String::from_utf8_lossy(&f.bytes));
        let index = index.unwrap_or_default().into_owned();
        let found: Vec<&str> = FAMILIES.iter().map(|((name, _), _)| *name).filter(|name| has(name)).collect();
        for ((name, _), _) in FAMILIES {
            let line = format!("require_relative \"spec/{}\"\n", name.trim_end_matches(".rb"));
            assert_eq!(index.contains(&line), found.contains(name), "{name}");
        }
        found
    }

    #[test]
    fn a_project_has_the_families_its_names_reach() {
        assert_eq!(families_for("Spec.int(a + b)"), Vec::<&str>::new());
        assert_eq!(families_for("Spec::Type.identity"), Vec::<&str>::new());
        assert_eq!(families_for("Spec::Words.wrap(a, 8, false)"), ["scalar.rb", "word.rb"]);
        assert_eq!(families_for("Spec.exact(a + b)"), ["scalar.rb", "rounding.rb", "decimal.rb", "exact.rb"]);
    }

    /// The table says what the files say: each name is declared in its file, and every file is in the index.
    #[test]
    fn each_family_gives_what_the_table_says() {
        for ((file, text), given) in FAMILIES {
            for name in *given {
                let end = &name[name.rfind([':', '.']).map_or(0, |at| at + 1)..];
                let ways = [format!("  module {end}\n"), format!(" {end} = "), format!("  def self.{end}(")];
                let declared = ways.iter().any(|way| text.contains(way.as_str()));
                assert!(declared, "{file} does not declare {name}");
            }
        }
        let listed: Vec<&str> = INDEX.lines().filter_map(required).collect();
        let files = BASE.iter().chain(FAMILIES.iter().map(|(file, _)| file)).map(|(file, _)| *file);
        let files: Vec<&str> = files.filter(|file| !file.starts_with("testing")).collect();
        assert_eq!(listed, files);
    }
}
