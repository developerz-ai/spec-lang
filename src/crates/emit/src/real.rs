//! The files of a library's runtime for one language, `real/<lang>/`: in the directory `use` found the library in, or
//! in the toolchain.

use spec_lang_ir::LibFrom;
use spec_lang_lir::OutFile;
use spec_lang_wire::shown;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/runtimes.rs"));

/// What the runtime says of itself.
pub(crate) const CONF: &str = "runtime.conf";

#[derive(Clone, Debug)]
pub(crate) enum Real {
    /// `<library>/real/<lang>`.
    Dir(PathBuf),
    /// The path under `libs/` that its files begin with: `cli/real/rust/`.
    Bundled(String),
}

impl Real {
    /// The runtime of the library `name` that is at `from`, when it has one for `lang`.
    pub(crate) fn of(from: &LibFrom, name: &str, lang: &str) -> Option<Real> {
        match from {
            LibFrom::Dir(dir) => {
                let dir = dir.join("real").join(lang);
                dir.join(CONF).is_file().then_some(Real::Dir(dir))
            }
            LibFrom::Bundled => {
                let under = format!("{name}/real/{lang}/");
                let has = bundled(&under).any(|(rest, ..)| rest == CONF);
                has.then_some(Real::Bundled(under))
            }
        }
    }

    /// Where it is, for a message.
    pub(crate) fn place(&self) -> String {
        match self {
            Real::Dir(dir) => shown(dir),
            Real::Bundled(under) => format!("libs/{}", under.trim_end_matches('/')),
        }
    }

    /// The text of its `runtime.conf`.
    pub(crate) fn conf(&self) -> Result<String> {
        match self {
            Real::Dir(dir) => std::fs::read_to_string(dir.join(CONF)),
            Real::Bundled(under) => {
                let conf = bundled(under).find(|(rest, ..)| *rest == CONF).map(|(_, bytes, _)| bytes.to_vec());
                String::from_utf8(conf.unwrap_or_default()).map_err(Error::other)
            }
        }
    }

    /// Every file a printed project gets of it, by its path below it: not `runtime.conf`, a `README.md` or a dotfile.
    pub(crate) fn files(&self) -> Result<Vec<OutFile>> {
        let mut out = Vec::new();
        match self {
            Real::Dir(dir) => copy(dir, "", &mut out)?,
            Real::Bundled(under) => {
                out.extend(bundled(under).map(|(rest, bytes, run)| OutFile::new(rest, bytes, run)));
            }
        }
        out.retain(|f| f.path != CONF);
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }
}

/// The files of the toolchain under `under`, each by the rest of its path.
fn bundled(under: &str) -> impl Iterator<Item = (&'static str, &'static [u8], bool)> {
    RUNTIMES.iter().filter_map(move |(path, bytes, run)| Some((path.strip_prefix(under)?, *bytes, *run)))
}

fn copy(dir: &Path, into: &str, out: &mut Vec<OutFile>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str());
        let name = name.ok_or_else(|| Error::other(format!("{}: not a UTF-8 name", shown(&path))))?;
        if name.starts_with('.') || name == "README.md" {
            continue;
        }
        let to = if into.is_empty() { name.to_string() } else { format!("{into}/{name}") };
        if path.is_dir() {
            copy(&path, &to, out)?;
        } else {
            out.push(OutFile::new(to, std::fs::read(&path)?, is_executable(&path)?));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> Result<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A printed project is the same whether its library came with the toolchain or from the directory it was made of.
    #[test]
    fn a_runtime_in_the_toolchain_is_the_one_in_libs() {
        let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs");
        let mut seen = 0;
        for name in ["cli", "game", "raylib"] {
            for lang in ["rust", "ts", "ruby", "cpp"] {
                let [held, found] = [LibFrom::Bundled, LibFrom::Dir(libs.join(name))]
                    .map(|from| Real::of(&from, name, lang).unwrap_or_else(|| unreachable!("{name} has no {lang}")));
                assert_eq!(held.conf().ok(), found.conf().ok(), "{name} {lang}");
                let files = |real: &Real| real.files().map(|f| f.into_iter().map(|f| (f.path, f.bytes, f.executable)));
                let [held, found] = [held, found].map(|real| files(&real).map(Vec::from_iter).unwrap_or_default());
                assert_eq!(held, found, "{name} {lang}");
                seen += held.len();
            }
        }
        assert!(seen > 40, "only {seen} files");
        assert!(Real::of(&LibFrom::Bundled, "text", "rust").is_none());
    }
}
