//! The files of a cache: whatever happens to them costs a run and never changes a result.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Shelf, Trouble};
use spec_lang_ident::{Hash, Space};
use spec_lang_wire::{Json, Object, sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("files-{name}"));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn hash(n: usize) -> Hash {
    Hash(sha256(&[&n.to_be_bytes()]))
}

fn entry(n: usize) -> Json {
    Object::new().set("n", n).set("text", "é\n").into()
}

/// Every file under `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let read = fs::read_dir(dir).into_iter().flatten().map(|e| e.unwrap().path());
    read.flat_map(|e| if e.is_dir() { files(&e) } else { vec![e] }).collect()
}

#[test]
fn an_entry_is_read_as_it_was_written_and_only_on_its_shelf() {
    let cache = Cache::at(&place("shelf"));
    assert_eq!(cache.get(Shelf::Passes, &hash(1)), None);
    cache.put(Shelf::Passes, &hash(1), entry(1));
    assert_eq!(cache.get(Shelf::Passes, &hash(1)), Some(entry(1)));
    assert_eq!((cache.get(Shelf::Replays, &hash(1)), cache.get(Shelf::Passes, &hash(2))), (None, None));
    cache.put(Shelf::Passes, &hash(1), entry(2));
    assert_eq!(cache.get(Shelf::Passes, &hash(1)), Some(entry(2)));
    assert_eq!(cache.trouble(), Trouble::default());
}

/// Cut anywhere, one bit turned anywhere, empty, or another entry's: it is not there, and it is counted once.
#[test]
fn a_damaged_entry_is_not_there() {
    let dir = place("damage");
    let cache = Cache::at(&dir);
    cache.put(Shelf::Passes, &hash(1), entry(1));
    let path = files(&dir).pop().unwrap();
    let whole = fs::read(&path).unwrap();
    cache.put(Shelf::Passes, &hash(2), entry(2));
    let other = fs::read(files(&dir).into_iter().find(|f| *f != path).unwrap()).unwrap();
    let cut = (0..whole.len()).map(|n| whole[..n].to_vec());
    let turned = (0..whole.len() * 8).map(|bit| {
        let mut bytes = whole.clone();
        bytes[bit / 8] ^= 1 << (bit % 8);
        bytes
    });
    let mut damaged = 0;
    for bytes in cut.chain(turned).chain([other, [whole.clone(), whole.clone()].concat()]) {
        fs::write(&path, &bytes).unwrap();
        assert_eq!(cache.get(Shelf::Passes, &hash(1)), None, "{:?}", String::from_utf8_lossy(&bytes));
        damaged += 1;
        assert_eq!(cache.trouble().damaged, damaged);
        assert!(!path.exists(), "it is out of the way");
    }
    cache.put(Shelf::Passes, &hash(1), entry(1));
    assert_eq!(fs::read(&path).unwrap(), whole, "the same entry is the same file");
    assert_eq!(cache.get(Shelf::Passes, &hash(1)), Some(entry(1)));
}

#[test]
fn where_nothing_can_be_written_nothing_is_kept_and_that_is_said() {
    let dir = place("unwritable");
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::write(&dir, "a file, where the directory would be").unwrap();
    let cache = Cache::at(&dir);
    cache.put(Shelf::Passes, &hash(1), entry(1));
    cache.put(Shelf::Passes, &hash(2), entry(2));
    assert_eq!(cache.get(Shelf::Passes, &hash(1)), None);
    assert!(cache.trouble().unwritten.unwrap().contains("files-unwritable"));
}

/// Whoever writes and reads at once, an entry is whole or not there.
#[test]
fn many_may_use_it_at_once() {
    let dir = place("shared");
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                // One each, as processes have.
                let cache = Cache::at(&dir);
                for n in (0..300).map(|n| n % 20) {
                    cache.put(Shelf::Passes, &hash(n), entry(n));
                    assert_eq!(cache.get(Shelf::Passes, &hash(n)), Some(entry(n)));
                }
                assert_eq!(cache.trouble(), Trouble::default());
            });
        }
    });
    assert_eq!(files(&dir).len(), 20, "no file is left behind");
}

/// The files are bounded, and the ones that were written last stay.
#[test]
fn the_oldest_leave_a_full_box() {
    let dir = place("full");
    let cache = Cache::at(&dir);
    // Hashes of one box.
    let box_of = |n: u8| Hash([&[7, n][..], &[0; 30]].concat().try_into().unwrap());
    for n in 0..200 {
        cache.put(Shelf::Passes, &box_of(n), entry(n.into()));
        let count = files(&dir).len();
        assert!((usize::from(n) + 1).min(48) <= count && count <= 64, "{count} files after {n}");
        assert_eq!(cache.get(Shelf::Passes, &box_of(n)), Some(entry(n.into())));
    }
    assert_eq!(cache.get(Shelf::Passes, &box_of(0)), None);
}

#[test]
fn an_entry_is_found_by_the_start_of_its_handle() {
    let cache = Cache::at(&place("handle"));
    (0..50).for_each(|n| cache.put(Shelf::Replays, &hash(n), entry(n)));
    let handle = Space::Replay.of(hash(7)).to_string();
    let find = |text: &str| cache.find(Shelf::Replays, &text.parse().unwrap()).map_err(|e| e.to_string());
    assert_eq!(find(&handle), Ok(entry(7)));
    assert_eq!(find("c:0000"), Err("nothing has the handle `c:0000`".into()));
}
