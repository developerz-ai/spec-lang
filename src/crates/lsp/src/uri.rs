//! `file:` addresses and paths.

use spec_lang_wire::of_windows;
use std::path::{Path, PathBuf};

const FILE: &str = "file://";

/// The path of a file; `None` for a document that is none.
pub(crate) fn path(uri: &str) -> Option<PathBuf> {
    path_on(cfg!(windows), uri).map(PathBuf::from)
}

pub(crate) fn uri(path: &Path) -> String {
    uri_on(cfg!(windows), &path.to_string_lossy())
}

/// Of Windows an address has the drive behind a slash, which its paths have not: `file:///c%3A/x` is `c:/x`. A share has
/// its machine where the host stands: `file://files/ana/x` is `//files/ana/x`. Elsewhere the host is this machine.
fn path_on(windows: bool, uri: &str) -> Option<String> {
    let rest = uri.strip_prefix(FILE)?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let path = decoded(path)?;
    if !windows {
        return Some(path);
    }
    let has_drive = matches!(path.as_bytes(), [b'/', drive, b':', ..] if drive.is_ascii_alphabetic());
    Some(match decoded(host)?.as_str() {
        "" | "localhost" if has_drive => path[1..].to_string(),
        "" => path,
        // A volume without a letter, whose name takes no `/`.
        "?" => format!(r"\\?{}", path.replace('/', r"\")),
        machine => format!("//{machine}{path}"),
    })
}

/// `text` with the byte that `%C3` says in its place.
fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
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
    String::from_utf8(out).ok()
}

fn uri_on(windows: bool, path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    let of_a_drive = || {
        let path = of_windows(path).replace('\\', "/");
        // The machine of a share stands where the host does.
        path.strip_prefix("//").map_or_else(|| format!("/{}", path.trim_start_matches('/')), str::to_string)
    };
    let path = if windows { of_a_drive() } else { path.to_string() };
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
        assert_eq!(uri_on(true, r"\\?\C:\a\b.slg"), "file:///C%3A/a/b.slg", "as the system says it");
    }

    #[test]
    fn a_share_of_windows_keeps_its_machine() {
        for path in [r"\\files\ana\x y.slg", r"\\?\UNC\files\ana\x y.slg", "//files/ana/x y.slg"] {
            assert_eq!(uri_on(true, path), "file://files/ana/x%20y.slg");
        }
        for uri in ["file://files/ana/x%20y.slg", "file:////files/ana/x%20y.slg"] {
            assert_eq!(path_on(true, uri), Some("//files/ana/x y.slg".into()));
        }
        assert_eq!(path_on(true, "file://localhost/c%3A/x.slg"), Some("c:/x.slg".into()));
        // Without a drive it is a share of this machine.
        assert_eq!(path_on(true, "file://localhost/share/x.slg"), Some("//localhost/share/x.slg".into()));
        assert_eq!(path_on(true, &uri_on(true, r"\\localhost\share\x.slg")), Some("//localhost/share/x.slg".into()));
        let volume = r"\\?\Volume{4c1b02c1-0000}\shop\x.slg";
        assert_eq!(path_on(true, &uri_on(true, volume)), Some(volume.into()));
    }
}
