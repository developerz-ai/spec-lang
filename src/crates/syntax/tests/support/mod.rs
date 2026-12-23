//! Every spec-lang text of the repository, and the laws of the formatter.

#![allow(dead_code)]

use spec_lang_syntax::fence::slg_fences;
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Punct, TokenKind};
use spec_lang_syntax::{FileId, format, parse_file};
use std::path::{Path, PathBuf};

pub const FILE: FileId = FileId(0);

/// Where the texts are: every `.slg` file and every `slg` fence of a Markdown file under these.
const ROOTS: [&str; 8] =
    ["README.md", "docs", "libs", "pocs/todo-app/src", "pocs/platformer/src", "src/corpus", "src/golden", "src/crates"];

/// Each text with where it is.
pub fn texts() -> Vec<(String, String)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files = Vec::new();
    for root in ROOTS {
        walk(&repo.join(root), &mut files);
    }
    let mut out = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        let name = file.strip_prefix(&repo).unwrap().display().to_string();
        if name.ends_with(".md") {
            out.extend(slg_fences(&text).into_iter().map(|f| (format!("{name}:{}", f.first_line), f.body)));
        } else {
            out.push((name, text));
        }
    }
    assert!(out.len() > 300, "found only {} texts: is the whole repository there?", out.len());
    out
}

fn walk(at: &Path, out: &mut Vec<PathBuf>) {
    if at.ends_with("node_modules") || at.ends_with("target") {
        return;
    }
    if at.is_dir() {
        let mut inside: Vec<_> = std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path()).collect();
        inside.sort();
        inside.iter().for_each(|p| walk(p, out));
    } else if at.extension().is_some_and(|e| e == "slg" || e == "md") {
        out.push(at.to_path_buf());
    }
}

/// The laws of `fmt` on a text that parses, or which one it breaks.
pub fn laws(src: &str) -> Result<(), String> {
    let new = format(FILE, src).map_err(|e| format!("does not format: {}", e[0]))?;
    let again = format(FILE, &new).map_err(|e| format!("does not parse after it: {}\n{new}", e[0]))?;
    let same = |law: &str, a: String, b: String| {
        if a == b { Ok(()) } else { Err(format!("{law}\n--- one\n{a}\n--- other\n{b}\n--- formatted\n{new}")) }
    };
    same("a second time changes more", again, new.clone())?;
    same("the tree is not the same", tree(src), tree(&new))?;
    same("the words are not the same", words(src), words(&new))?;
    same("the comments are not the same", comments(src), comments(&new))?;
    match new.lines().find(|l| l.trim_end() != *l) {
        Some(line) => Err(format!("white space ends the line {line:?}\n{new}")),
        None if !new.is_empty() && (!new.ends_with('\n') || new.ends_with("\n\n")) => {
            Err(format!("does not end in one line break\n{new}"))
        }
        None => Ok(()),
    }
}

/// The tree without its places and its comments.
fn tree(src: &str) -> String {
    let mut file = parse_file(FILE, src).unwrap();
    file.comments.clear();
    let mut out = String::new();
    for (i, part) in format!("{file:?}").split("Span {").enumerate() {
        // What stands behind a span starts after its brace.
        out.push_str(if i == 0 { part } else { part.split_once('}').unwrap().1 });
    }
    out.split("raw_offset: ").map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit())).collect()
}

/// Every word in ASCII, one after the other, without the commas after a last item.
fn words(src: &str) -> String {
    let toks = lex(FILE, src);
    let mut out = String::new();
    for (i, t) in toks.iter().enumerate() {
        let text = &src[t.span.lo as usize..t.span.hi as usize];
        let closes = |k: TokenKind| matches!(k, TokenKind::Punct(Punct::RParen | Punct::RBracket));
        match t.kind {
            TokenKind::Punct(Punct::Comma) if toks.get(i + 1).is_some_and(|n| closes(n.kind)) => {}
            TokenKind::Punct(p) => out.push_str(p.ascii()),
            TokenKind::Num => out.push_str(&text.replace(['µ', 'μ'], "u")),
            _ => out.push_str(text),
        }
    }
    out
}

fn comments(src: &str) -> String {
    let file = parse_file(FILE, src).unwrap();
    file.comments.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\n")
}
