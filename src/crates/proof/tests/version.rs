//! A changed kernel has another version. A `proven` row names the version
//! that accepted its certificate, so one number must not mean two checkers.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_proof::VERSION;
use std::fs;
use std::path::Path;

/// FNV-1a over each file's name and bytes, in the order of the names.
fn hash_of_the_source() -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = fs::read_dir(source).unwrap().map(|entry| entry.unwrap().path()).collect();
    files.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        for byte in name.bytes().chain(fs::read(&file).unwrap()) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

#[test]
fn a_changed_source_has_a_new_version() {
    let lock = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("version.lock")).unwrap();
    let versions: Vec<(u32, &str)> = lock
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_once(' ').unwrap())
        .map(|(version, hash)| (version.parse().unwrap(), hash))
        .collect();
    let numbers: Vec<u32> = versions.iter().map(|&(version, _)| version).collect();
    assert_eq!(numbers, (1..=VERSION).collect::<Vec<_>>(), "version.lock has one line per version, up to VERSION");
    let hash = hash_of_the_source();
    assert_eq!(
        versions.last().map(|&(_, hash)| hash),
        Some(hash.as_str()),
        "src/ is not what version {VERSION} was: raise VERSION in src/lib.rs, and add the line for it to version.lock"
    );
}
