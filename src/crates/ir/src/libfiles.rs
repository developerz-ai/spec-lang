//! The libraries that are part of the toolchain: what `use` reads of each, put into the binary by `build.rs`. A
//! printer has their runtimes (`spec_lang_emit::library`).

include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

/// The text of a file of a library, by its path under `libs/`: `cli/vocab.slg`.
pub(crate) fn bundled(path: &str) -> Option<&'static str> {
    BUNDLED.iter().find(|(p, _)| *p == path).map(|(_, text)| *text)
}

/// The libraries, by name.
pub(crate) fn names() -> Vec<&'static str> {
    let mut names: Vec<&str> = BUNDLED.iter().filter_map(|(p, _)| Some(p.split_once('/')?.0)).collect();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::{bundled, names};

    #[test]
    fn a_library_is_known_by_its_directory() {
        assert_eq!(names(), ["cli", "desktop", "errors", "game", "ml", "raylib", "text", "vocab"]);
        assert!(bundled("cli/vocab.slg").is_some_and(|text| text.contains("handler out")));
        // Every program has `core` without a `use`; `text` brings no words.
        assert_eq!((bundled("core/vocab.slg"), bundled("text/vocab.slg")), (None, None));
    }
}
