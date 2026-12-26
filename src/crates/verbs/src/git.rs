//! The files of a directory as a commit has them. Git is asked and nothing is written.

use spec_lang_wire::shown;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The commit a revision names.
pub(crate) fn commit(dir: &Path, rev: &str) -> Result<String, String> {
    let commit = format!("{rev}^{{commit}}");
    let hash = ask(dir, ["rev-parse", "--verify", "--quiet", "--end-of-options", &commit], b"").map_err(|why| {
        if why.is_empty() { format!("`{rev}` is no commit of the repository of {}", shown(dir)) } else { why }
    })?;
    Ok(text(hash)?.trim().to_string())
}

/// The commit where the history of what is checked out left `rev`, a branch or a commit: what somebody else put into
/// that branch since is no change of who works here.
pub(crate) fn fork(dir: &Path, rev: &str) -> Result<String, String> {
    let of = commit(dir, rev)?;
    let base = ask(dir, ["merge-base", &of, "HEAD"], b"").map_err(|why| match why.is_empty() {
        true => format!(
            "`{rev}` and what is checked out have no commit in common here; a clone that is not deep enough has not \
             all of them: `git fetch --unshallow`"
        ),
        false => why,
    })?;
    Ok(text(base)?.trim().to_string())
}

/// The trailers `key: ...` of the messages of the commits since `commit`, the first commit first, each with the short
/// name of its commit.
pub(crate) fn trailers(dir: &Path, commit: &str, key: &str) -> Result<Vec<(String, String)>, String> {
    let format = format!("--format=%h%x1f%(trailers:key={key},valueonly,unfold,separator=%x1f)%x1e");
    let log = text(ask(dir, ["log", "--reverse", &format, &format!("{commit}..HEAD")], b"")?)?;
    let of = |entry: &str| {
        let mut parts = entry.trim_start().split('\x1f');
        let commit = parts.next().unwrap_or_default().to_string();
        parts.filter(|said| !said.trim().is_empty()).map(|said| (commit.clone(), said.trim().to_string())).collect()
    };
    Ok(log.split('\x1e').flat_map(|entry| -> Vec<(String, String)> { of(entry) }).collect())
}

/// The files under `dir` that `wanted` picks by their path from it.
pub(crate) fn files(
    dir: &Path,
    commit: &str,
    wanted: impl Fn(&Path) -> bool,
) -> Result<BTreeMap<PathBuf, String>, String> {
    let listed = text(ask(dir, ["ls-tree", "-r", "-z", commit], b"")?)?;
    // `<mode> blob <hash>\t<path>`
    let blobs = listed.split('\0').filter_map(|line| {
        let (about, path) = line.split_once('\t')?;
        Some((PathBuf::from(path), about.split(' ').next_back()?.to_string()))
    });
    let (paths, hashes): (Vec<PathBuf>, Vec<String>) = blobs.filter(|(path, _)| wanted(path)).unzip();
    let asked: String = hashes.iter().map(|hash| format!("{hash}\n")).collect();
    let contents = ask(dir, ["cat-file", "--batch"], asked.as_bytes())?;
    let mut rest = contents.as_slice();
    let mut files = BTreeMap::new();
    for path in paths {
        // `<hash> blob <size>`, the content, a line's end.
        let garbled = || format!("git gave no content for {} at {commit}", shown(&path));
        let end = rest.iter().position(|b| *b == b'\n').ok_or_else(garbled)?;
        let size = std::str::from_utf8(&rest[..end]).ok().and_then(|head| head.rsplit(' ').next()?.parse().ok());
        let size: usize = size.ok_or_else(garbled)?;
        let content = rest.get(end + 1..end + 1 + size).ok_or_else(garbled)?.to_vec();
        rest = rest.get(end + size + 2..).ok_or_else(garbled)?;
        files.insert(path, text(content)?.replace("\r\n", "\n"));
    }
    Ok(files)
}

/// The files under `dir` that are not as `commit` has them, by their path from it. A directory of no repository is no
/// commit's.
pub(crate) fn changed(dir: &Path, commit: &str) -> Result<Vec<PathBuf>, String> {
    let mut all = Vec::new();
    for args in [
        &["diff", "--name-only", "--relative", "-z", commit, "--", "."][..],
        &["ls-files", "--others", "--exclude-standard", "-z", "--", "."],
    ] {
        let said = text(ask(dir, args, b"")?)?;
        all.extend(said.split('\0').filter(|path| !path.is_empty()).map(PathBuf::from));
    }
    all.sort();
    Ok(all)
}

/// Whether two directories are of one repository.
pub(crate) fn same_repository(a: &Path, b: &Path) -> bool {
    let of = |dir: &Path| ask(dir, ["rev-parse", "--show-toplevel"], b"").ok();
    of(a).is_some_and(|top| of(b) == Some(top))
}

fn text(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|e| format!("git gave no UTF-8: {e}"))
}

fn ask(dir: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>, input: &[u8]) -> Result<Vec<u8>, String> {
    let mut git = Command::new("git");
    // A hook runs with these set for its own repository, `.git` from its own directory: the question is about `dir`.
    for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
        git.env_remove(of_a_hook);
    }
    git.arg("-C").arg(dir).args(args).env("GIT_OPTIONAL_LOCKS", "0");
    git.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut git = git.spawn().map_err(|e| format!("git: {e}"))?;
    let mut stdin = git.stdin.take();
    let output = std::thread::scope(|s| {
        // Beside the reading: it may answer before it has read all.
        s.spawn(move || stdin.as_mut().map(|pipe| pipe.write_all(input)));
        git.wait_with_output()
    });
    let output = output.map_err(|e| format!("git: {e}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
