//! The files of `libs/` a program may `use`, embedded: a page has no disk.

use spec_lang_ir::LibPath;
use std::path::Path;

macro_rules! library_files {
    ($($path:literal),* $(,)?) => {
        /// Path under `libs/`, and text.
        const FILES: &[(&str, &str)] = &[$(($path, include_str!(concat!("../../../../libs/", $path)))),*];
    };
}

library_files![
    "cli/contract.slg",
    "cli/pretend.slg",
    "cli/vocab.slg",
    "desktop/vocab.slg",
    "game/contract.slg",
    "game/pretend.slg",
    "game/vocab.slg",
    "raylib/contract.slg",
    "raylib/pretend.slg",
    "raylib/vocab.slg",
    "text/contract.slg",
];

/// Where a program's `use <name>;` finds its library.
pub fn embedded() -> LibPath {
    let root = Path::new("libs");
    LibPath { dirs: vec![root.into()], files: FILES.iter().map(|(p, text)| (root.join(p), text.to_string())).collect() }
}

#[cfg(test)]
mod tests {
    use super::FILES;
    use std::path::Path;

    /// The list above is every `.slg` file of every library, so a new one cannot be forgotten. `core` is in the
    /// toolchain itself.
    #[test]
    fn every_library_file_is_embedded() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs");
        let mut found = Vec::new();
        let libraries = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().path());
        for library in libraries.filter(|p| p.is_dir() && !p.ends_with("core")) {
            for file in std::fs::read_dir(&library).unwrap().map(|e| e.unwrap().path()) {
                if file.extension().is_some_and(|x| x == "slg") {
                    found.push(file.strip_prefix(&root).unwrap().display().to_string());
                }
            }
        }
        found.sort();
        assert_eq!(found, FILES.iter().map(|(p, _)| *p).collect::<Vec<_>>());
    }
}
