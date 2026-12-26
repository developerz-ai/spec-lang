//! `file:` addresses and paths.

use std::path::{Path, PathBuf};

const FILE: &str = "file://";

/// The path of a file; `None` for a document that is none.
pub(crate) fn path(uri: &str) -> Option<PathBuf> {
    path_on(cfg!(windows), uri).map(PathBuf::from)
}

pub(crate) fn uri(path: &Path) -> String {
    uri_on(cfg!(windows), &path.to_string_lossy())
}

/// Of Windows an address has the drive behind a slash, which its paths have not: `file:///c%3A/x` is `c:/x`.
fn path_on(windows: bool, uri: &str) -> Option<String> {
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
    if windows && matches!(out[..], [b'/', drive, b':', ..] if drive.is_ascii_alphabetic()) {
        out.remove(0);
    }
    String::from_utf8(out).ok()
}

fn uri_on(windows: bool, path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    let path = if windows { format!("/{}", path.replace('\\', "/").trim_start_matches('/')) } else { path.to_string() };
    let escaped = path.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") });
    FILE.to_string() + &escaped.collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_the_same_after_its_address() {
        for p in ["/a/b.slg", "/with space/ü%/x#y.slg"] {
            assert_eq!(path_on(false, &uri_on(false, p)), Some(p.into()));
        }
        assert_eq!(path_on(false, "file:///c%3A/x"), Some("/c:/x".into()), "an editor escapes more");
        assert_eq!(path("untitled:Untitled-1"), None);
        assert_eq!(path_on(false, "file:///a%"), Some("/a%".into()));
    }

    #[test]
    fn a_path_of_windows_has_its_drive_first() {
        assert_eq!(uri_on(true, r"C:\Users\with space\x.slg"), "file:///C%3A/Users/with%20space/x.slg");
        for uri in ["file:///c%3A/Users/x.slg", "file:///c:/Users/x.slg"] {
            assert_eq!(path_on(true, uri), Some("c:/Users/x.slg".into()));
        }
        assert_eq!(path_on(true, &uri_on(true, r"C:\a\b.slg")), Some("C:/a/b.slg".into()));
    }
}
