//! An atomic replace after the rule: `<path>.<pid>.tmp` beside the store, `fsync`, `rename` over `<path>`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::sync::Once;

/// `<path><suffix>`: the lock and the temporary file live beside the store.
pub fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// A reader sees the old bytes or the new ones, never a mixture. On failure the temporary file is removed. Whoever calls
/// has the lock of the store for itself.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static SWEPT: Once = Once::new();
    SWEPT.call_once(|| sweep(path));
    let temporary = sibling(path, &format!(".{}.tmp", process::id()));
    let replaced = write_synced(&temporary, bytes).and_then(|()| fs::rename(&temporary, path));
    if replaced.is_err() {
        // The failure reported is the one above; a temporary that cannot be removed adds nothing to it.
        let _ = fs::remove_file(&temporary);
    }
    replaced
}

/// Removes what processes that were killed while they wrote this store have left beside it: all of the store, for ever.
/// Nobody who lives is writing one while the lock is held, and one whose process lives stays all the same.
pub fn sweep(path: &Path) {
    let Some(own) = path.file_name().and_then(|n| n.to_str()) else { return };
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // A folder that nobody may list keeps them, and takes the store all the same.
    let Ok(all) = fs::read_dir(folder) else { return };
    for file in all.flatten() {
        let name = file.file_name();
        if name.to_str().and_then(|n| writer(n, own)).is_some_and(is_gone) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// Whose file `<own>.<pid>.tmp` is.
fn writer<'n>(name: &'n str, own: &str) -> Option<&'n str> {
    let pid = name.strip_prefix(own)?.strip_prefix('.')?.strip_suffix(".tmp")?;
    let is_number = (1..=9).contains(&pid.len()) && pid.bytes().all(|b| b.is_ascii_digit()) && !pid.starts_with('0');
    is_number.then_some(pid)
}

/// Linux has a folder for each process. Elsewhere `ps` knows; where there is none, nobody can say, and it lives.
fn is_gone(pid: &str) -> bool {
    let all = Path::new("/proc");
    if all.join("self").exists() {
        return !all.join(pid).exists();
    }
    let ps = Command::new("ps").args(["-p", pid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    ps.is_ok_and(|asked| !asked.success())
}

/// Nobody but its owner may open the file.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // One that a killed process has left could be open to others: this is a new one.
    let _ = fs::remove_file(path);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
