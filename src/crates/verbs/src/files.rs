//! Writing what a printer gave. A file that already holds the same bytes is left alone (32:63), so the target's own
//! build sees a change only where there is one.

use spec_lang_diag::Diag;
use spec_lang_lir::OutFile;
use std::fs;
use std::path::Path;

/// How many files a project has, and how many of them were not there as printed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub files: usize,
    pub changed: usize,
}

impl std::fmt::Display for Written {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.changed {
            0 => write!(f, "{} files, none changed", self.files),
            n if n == self.files => write!(f, "{} files", self.files),
            n => write!(f, "{} files, {n} changed", self.files),
        }
    }
}

pub fn write(dir: &Path, files: &[OutFile]) -> Result<Written, Vec<Diag>> {
    let mut written = Written { files: files.len(), changed: 0 };
    for f in files {
        let path = dir.join(&f.path);
        let changed = write_one(&path, f).map_err(|e| vec![Diag::load(format!("{}: {e}", path.display()))])?;
        written.changed += usize::from(changed);
    }
    Ok(written)
}

fn write_one(path: &Path, f: &OutFile) -> std::io::Result<bool> {
    let same = fs::read(path).is_ok_and(|bytes| bytes == f.bytes);
    if !same {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, &f.bytes)?;
    }
    if f.executable {
        make_executable(path)?;
    }
    Ok(!same)
}

/// One that is executable stays as it is: to set what is set would touch the file.
#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if fs::metadata(path)?.permissions().mode() & 0o777 == 0o755 {
        return Ok(());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, text: &str) -> OutFile {
        OutFile::new(path, text, path.starts_with("bin/"))
    }

    #[test]
    fn a_file_with_the_same_bytes_is_not_written_again() {
        let dir = std::env::temp_dir().join(format!("spec-lang-files-{}", std::process::id()));
        let files = [file("lib/a.rb", "a"), file("bin/test", "b")];
        assert_eq!(write(&dir, &files).unwrap(), Written { files: 2, changed: 2 });
        let modified = |p: &str| fs::metadata(dir.join(p)).unwrap().modified().unwrap();
        let (a, b) = (modified("lib/a.rb"), modified("bin/test"));
        let next = [file("lib/a.rb", "a"), file("bin/test", "c")];
        assert_eq!(write(&dir, &next).unwrap(), Written { files: 2, changed: 1 });
        assert_eq!(modified("lib/a.rb"), a, "an unchanged file keeps its time");
        assert!(modified("bin/test") >= b);
        assert_eq!(fs::read(dir.join("bin/test")).unwrap(), b"c");
        fs::remove_dir_all(&dir).unwrap();
    }
}
