//! When the files of a program may say something else: the system tells it, where it can.

use notify::{Config, Event, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use spec_lang_cache::Stops;
use spec_lang_verbs::reading::Places;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// A save is several writes, and somebody may save many files at once: they are over when nothing came for so long.
const QUIET: Duration = Duration::from_millis(15);
/// After so long the files are read though more still comes.
const LONGEST: Duration = Duration::from_millis(250);
/// How often somebody has to look where the system does not tell.
const LOOK: Duration = Duration::from_millis(250);

/// Inotify watches one directory at a time, and one that holds a build has thousands below it. Here a tree costs what a
/// directory does, and only few of either can be watched.
const WHOLE_TREES: bool = cfg!(any(windows, target_os = "macos"));

/// Files that change, watched by the directories they are in.
#[derive(Debug, Default)]
pub struct Watch {
    /// `None` where the system does not tell.
    told: Option<Told>,
    /// Somebody asked it once: it is not asked again.
    asked: bool,
}

#[derive(Debug)]
struct Told {
    watcher: RecommendedWatcher,
    /// Something happened to these paths. None: nobody has to wait any more.
    tell: Sender<Vec<PathBuf>>,
    heard: Receiver<Vec<PathBuf>>,
    watched: BTreeSet<PathBuf>,
}

impl Watch {
    /// Watch these directories and no others. Whoever reads the files after this misses no change of them.
    pub fn follow(&mut self, places: Places) {
        if !self.asked {
            self.asked = true;
            self.told = Told::begin().ok();
        }
        if self.told.as_mut().is_some_and(|told| told.follow(places).is_err()) {
            self.told = None;
        }
    }

    /// Come back when a file may have changed and nobody is still writing.
    pub fn wait(&mut self) {
        if self.told.as_mut().is_none_or(|told| told.wait().is_err()) {
            self.told = None;
            std::thread::sleep(LOOK);
        }
    }

    /// Do `work`, and let it ask at any time whether `is_other` was true of the files since it began.
    pub fn during<T>(&mut self, is_other: impl Fn() -> bool + Sync, work: impl FnOnce(Stops<'_>) -> T) -> T {
        let (over, other) = (AtomicBool::new(false), AtomicBool::new(false));
        let wake = self.told.as_ref().map(|told| told.tell.clone());
        std::thread::scope(|threads| {
            threads.spawn(|| {
                while !over.load(Ordering::Relaxed) && !other.load(Ordering::Relaxed) {
                    self.wait();
                    if !over.load(Ordering::Relaxed) && is_other() {
                        other.store(true, Ordering::Relaxed);
                    }
                }
            });
            let done = work(&|| other.load(Ordering::Relaxed));
            over.store(true, Ordering::Relaxed);
            if let Some(wake) = wake {
                // It may have ended by itself.
                let _ = wake.send(Vec::new());
            }
            done
        })
    }
}

impl Told {
    fn begin() -> notify::Result<Told> {
        let (tell, heard) = channel();
        let telling = tell.clone();
        let hear = move |event: notify::Result<Event>| {
            // After an error, and where some were left out, anything may have changed: the empty path begins them all.
            let paths = event.ok().filter(|e| !e.need_rescan()).map_or_else(|| vec![PathBuf::new()], |e| e.paths);
            if paths.iter().any(|path| matters(path)) {
                // Nobody waits any more when this fails.
                let _ = telling.send(paths);
            }
        };
        // Reading the files is no change of them.
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        Ok(Told { watcher: RecommendedWatcher::new(hear, config)?, tell, heard, watched: BTreeSet::new() })
    }

    fn follow(&mut self, Places { mut dirs, trees }: Places) -> notify::Result<()> {
        let is_tree = |dir: &PathBuf| WHOLE_TREES && trees.contains(dir);
        dirs.retain(|dir| !dir.ancestors().skip(1).any(|above| is_tree(&above.to_path_buf())));
        for gone in self.watched.difference(&dirs) {
            // One that is not there any more is not watched any more.
            let _ = self.watcher.unwatch(gone);
        }
        for dir in dirs.difference(&self.watched) {
            let mode = if is_tree(dir) { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
            if let Err(why) = self.watcher.watch(dir, mode)
                && dir.is_dir()
            {
                return Err(why);
            }
        }
        self.watched = dirs;
        Ok(())
    }

    fn wait(&mut self) -> Result<(), RecvTimeoutError> {
        let first = self.heard.recv().map_err(|_| RecvTimeoutError::Disconnected)?;
        if first.is_empty() {
            return Ok(());
        }
        self.forget(&first);
        let latest = Instant::now() + LONGEST;
        loop {
            let left = latest.saturating_duration_since(Instant::now());
            match self.heard.recv_timeout(QUIET.min(left)) {
                Ok(paths) => self.forget(&paths),
                Err(RecvTimeoutError::Timeout) => return Ok(()),
                Err(gone) => return Err(gone),
            }
        }
    }

    /// Another directory may be in the place of one that something happened to, and what is watched is the old one.
    fn forget(&mut self, paths: &[PathBuf]) {
        let other: Vec<PathBuf> =
            self.watched.iter().filter(|dir| paths.iter().any(|path| dir.starts_with(path))).cloned().collect();
        for dir in other {
            let _ = self.watcher.unwatch(&dir);
            self.watched.remove(&dir);
        }
    }
}

/// Whether a program can be another one for what happened to this path: a source, a lock file, or what may be a directory.
fn matters(path: &Path) -> bool {
    let hidden = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
    !hidden && path.extension().is_none_or(|x| x == "slg" || x == "lock") || path.is_dir()
}
