//! `spec-lang parse`: form only, as the Lark checker does it.

use crate::args::Args;
use crate::sources::collect;
use spec_lang_syntax::{SourceFile, SourceMap, parse_all};

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &[], &[])?;
    if args.words.is_empty() {
        return Err("missing <path>".into());
    }
    let sources = collect(&args.words)?;
    let mut map = SourceMap::new();
    let mut failed = 0;
    let checked = sources.len();
    for s in sources {
        let text = s.text.clone();
        let id = map.add(SourceFile::new(s.path, s.text, s.first_line));
        let (_, errors) = parse_all(id, &text);
        failed += usize::from(!errors.is_empty());
        errors.iter().for_each(|e| eprintln!("{}", e.render(&map)));
    }
    crate::render::emit(&format!("slg: {checked} blocks, {failed} failed\n"));
    Ok(u8::from(failed > 0 || checked == 0))
}
