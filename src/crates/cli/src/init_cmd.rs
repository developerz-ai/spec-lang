//! `spec-lang init`: a new project.

use crate::args::Args;
use crate::render::emit;
use spec_lang_verbs::init::init;
use std::path::Path;

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &[], &[])?;
    let dir = match args.words.as_slice() {
        [] => ".",
        [dir] => dir,
        [_, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    match init(Path::new(dir)) {
        Ok(written) => {
            emit(&written.iter().map(|path| format!("{}\n", path.display())).collect::<String>());
            Ok(0)
        }
        Err(why) => {
            eprintln!("error: {why}");
            Ok(1)
        }
    }
}
