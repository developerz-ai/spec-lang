//! A folder on the disk for as long as somebody needs one: another program finds its files there, or a test does.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of this process, gone with all that is in it when dropped: also by a test that panics.
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    /// A new and empty one where the system keeps such things. What it is for stands in its name.
    pub fn new(what: &str) -> std::io::Result<Scratch> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let name = format!("spec-lang-{what}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        let dir = std::env::temp_dir().join(name);
        // It must be ours: a directory somebody else made is an error, not a place to write.
        std::fs::create_dir(&dir)?;
        Ok(Scratch(dir))
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Nothing reads what is left of it.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_its_own_and_gone_when_dropped_also_by_a_panic() {
        let (one, two) = (Scratch::new("x").unwrap(), Scratch::new("x").unwrap());
        std::fs::write(one.join("a"), "1").unwrap();
        assert!(!two.join("a").exists());
        let dirs = [one.to_path_buf(), two.to_path_buf()];
        drop(one);
        let red = std::panic::catch_unwind(move || std::fs::read(two.join("a")).unwrap());
        assert_eq!((red.is_err(), dirs.map(|d| d.exists())), (true, [false, false]));
    }
}
