//! `file:` addresses and paths.

use std::path::{Path, PathBuf};

const FILE: &str = "file://";

/// The path of a file; `None` for a document that is none.
pub(crate) fn path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix(FILE)?;
    // Behind the slashes stands the host, which is this one.
    let bytes = &rest.as_bytes()[rest.find('/')?..];
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match hex.filter(|_| b == b'%').and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

pub(crate) fn uri(path: &Path) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    let path = path.to_string_lossy();
    let escaped = path.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") });
    FILE.to_string() + &escaped.collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_the_same_after_its_address() {
        for p in ["/a/b.slg", "/with space/ü%/x#y.slg"] {
            assert_eq!(path(&uri(Path::new(p))), Some(PathBuf::from(p)));
        }
        assert_eq!(path("file:///c%3A/x"), Some(PathBuf::from("/c:/x")), "an editor escapes more");
        assert_eq!(path("untitled:Untitled-1"), None);
        assert_eq!(path("file:///a%"), Some(PathBuf::from("/a%")));
    }
}
