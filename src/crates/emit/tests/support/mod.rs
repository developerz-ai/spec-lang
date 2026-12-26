//! A program over libraries a test writes itself, so no test depends on what `libs/` holds.

use spec_lang_ir::LibPath;
use spec_lang_lir::facts::Facts;
use spec_lang_lir::{Lir, Manifest};
use spec_lang_types::Checked;
use std::path::{Path, PathBuf};

pub struct Program {
    pub lir: Lir,
    pub facts: Facts,
}

impl Program {
    pub fn app(&self) -> &Manifest {
        &self.lir.apps[0]
    }
}

/// A directory of this test's own, with these files.
pub fn directory(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// The libraries of the toolchain.
#[allow(dead_code)]
pub fn libs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs")
}

/// A directory with all that is in it.
#[allow(dead_code)]
pub fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let into = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &into);
        } else {
            std::fs::copy(entry.path(), into).unwrap();
        }
    }
}

/// Modules by name and text, over the libraries in `libs`.
pub fn program(libs: PathBuf, modules: &[(&str, &str)]) -> Program {
    let sources = modules
        .iter()
        .map(|(name, text)| {
            (name.to_string(), format!("spec/{}.slg", name.replace('.', "/")), format!("use shell;\n{text}"))
        })
        .collect();
    let p = spec_lang_ir::load_sources_with(sources, &LibPath { dirs: vec![libs], ..LibPath::default() })
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap_or_else(|ds| panic!("{ds:?}"));
    let facts = Facts::of(&lir);
    Program { lir, facts }
}

/// A library that runs an app from a shell, with a handler.
pub const SHELL: &str = "@allows(on)
note cmd(name: Text);
@allows(app)
note bin(name: Text);
@uses(say.write)
handler say {
  @uses(say.write)
  rule line(text: Text);
}
";
