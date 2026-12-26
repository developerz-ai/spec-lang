//! Paths, as people and programs read them.

use std::path::Path;

/// A path as every message and reply writes it: with `/` between its parts, on Windows too, which takes it back as it stands.
/// So a reply says the same of a program on every system.
pub fn shown(path: impl AsRef<Path>) -> String {
    let path = path.as_ref().display().to_string();
    if cfg!(windows) { of_windows(&path) } else { path }
}

/// The same as one word of a shell, in a command that somebody copies: in quotes where a sign of it means something there.
pub fn typed(path: impl AsRef<Path>) -> String {
    let path = shown(path);
    let is_plain = |c: char| c.is_alphanumeric() || "/._-+:@%,".contains(c);
    if path.chars().all(is_plain) { path } else { format!("'{}'", path.replace('\'', r"'\''")) }
}

/// `\\?\` stands before a path that the system has followed to its end. With `/` it would mean another one, so it goes
/// where there is a drive or a share to say the same by. A volume without a letter has no other name, and keeps it.
pub fn of_windows(path: &str) -> String {
    let plain = match path.strip_prefix(r"\\?\") {
        Some(rest) => match rest.strip_prefix(r"UNC\") {
            Some(share) => format!(r"\\{share}"),
            None if matches!(rest.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic()) => rest.to_string(),
            None => return path.to_string(),
        },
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
            (r"\\?\Volume{4c1b02c1-0000}\shop\stock.slg", r"\\?\Volume{4c1b02c1-0000}\shop\stock.slg"),
        ] {
            assert_eq!(of_windows(path), is);
        }
    }

    #[test]
    fn a_path_in_a_command_is_one_word() {
        for (path, is) in [
            ("out/Shop/bin/build", "out/Shop/bin/build"),
            ("caf\u{e9}/out", "caf\u{e9}/out"),
            ("my app/bin/check", "'my app/bin/check'"),
            ("a$(b);c", "'a$(b);c'"),
            ("n=1/bin/build", "'n=1/bin/build'"),
            ("ana's/out", r"'ana'\''s/out'"),
        ] {
            assert_eq!(typed(path), is);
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
