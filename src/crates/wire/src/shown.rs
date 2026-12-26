//! Paths, as people and programs read them.

use std::path::Path;

/// A path as every message and reply writes it: with `/` between its parts, on Windows too, which takes it back as it stands.
/// So a reply says the same of a program on every system.
pub fn shown(path: impl AsRef<Path>) -> String {
    let path = path.as_ref().display().to_string();
    if cfg!(windows) { of_windows(&path) } else { path }
}

/// `\\?\` stands before a path that the system has followed to its end. With `/` it would mean another one.
fn of_windows(path: &str) -> String {
    let plain = match path.strip_prefix(r"\\?\") {
        Some(rest) => rest.strip_prefix(r"UNC\").map_or_else(|| rest.to_string(), |share| format!(r"\\{share}")),
        None => path.to_string(),
    };
    plain.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_of_windows_is_written_with_the_sign_of_all_others() {
        for (path, is) in [
            (r"shop\stock.slg", "shop/stock.slg"),
            (r".\stock.slg", "./stock.slg"),
            (r"..\..\other\stock.slg", "../../other/stock.slg"),
            (r"C:\work\shop\stock.slg", "C:/work/shop/stock.slg"),
            (r"C:/work/shop\stock.slg", "C:/work/shop/stock.slg"),
            (r"\\?\C:\work\shop\stock.slg", "C:/work/shop/stock.slg"),
            (r"\\files\ana\stock.slg", "//files/ana/stock.slg"),
            (r"\\?\UNC\files\ana\stock.slg", "//files/ana/stock.slg"),
        ] {
            assert_eq!(of_windows(path), is);
        }
    }

    #[test]
    fn elsewhere_a_name_may_have_that_sign_in_it() {
        assert_eq!(shown(Path::new("shop").join("stock.slg")), "shop/stock.slg");
        if !cfg!(windows) {
            assert_eq!(shown(r"a\b.slg"), r"a\b.slg");
        }
    }
}
