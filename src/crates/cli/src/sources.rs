//! Finding the texts `parse` checks: `.slg` files whole, `.md` files by fence.

use spec_lang_syntax::fence::slg_fences;
use spec_lang_wire::shown;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One text to parse: where it came from and its first line number.
#[derive(Debug)]
pub struct Source {
    pub path: String,
    pub text: String,
    pub first_line: u32,
    /// The file that it is, or is in, byte for byte as it was read.
    pub file: Rc<str>,
}

/// Every `.slg` file and `slg` fence under `paths`, in sorted path order.
pub fn collect(paths: &[&str]) -> Result<Vec<Source>, String> {
    let mut files = Vec::new();
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            walk(path, &mut files).map_err(|e| format!("{p}: {e}"))?;
        } else if path.is_file() {
            files.push(path.to_path_buf());
        } else {
            return Err(format!("{p}: no such file or directory"));
        }
    }
    let mut out = Vec::new();
    for f in files {
        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "slg" && ext != "md" {
            continue;
        }
        let name = shown(&f);
        let file: Rc<str> = std::fs::read_to_string(&f).map_err(|e| format!("{name}: {e}"))?.into();
        // As Python's text mode reads it.
        let text = file.replace("\r\n", "\n");
        if ext == "slg" {
            out.push(Source { path: name, text, first_line: 1, file });
        } else {
            for fence in slg_fences(&text) {
                let (path, file) = (name.clone(), Rc::clone(&file));
                out.push(Source { path, text: fence.body, first_line: fence.first_line, file });
            }
        }
    }
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    entries.sort();
    for e in entries {
        if e.is_dir() {
            walk(&e, out)?;
        } else {
            out.push(e);
        }
    }
    Ok(())
}
