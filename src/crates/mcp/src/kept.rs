//! What a reply speaks of by a handle, for as long as the process lives: the rest of a long text, and the edits that a
//! diagnostic offers. A handle is made of what it stands for, so it never means something else.

use spec_lang_ident::{Hash, Space};
use spec_lang_verbs::edit::Request;
use spec_lang_wire::sha256;
use std::collections::BTreeMap;

/// The bytes of a reply, a couple of thousand tokens. A longer one says how to go on.
const PAGE: usize = 8 * 1024;

#[derive(Default)]
pub(crate) struct Kept {
    texts: BTreeMap<String, String>,
    fixes: BTreeMap<String, Request>,
}

impl Kept {
    /// `text`, or its first page and the call that gives the next one.
    pub(crate) fn page(&mut self, text: String) -> String {
        if text.len() <= PAGE {
            return text;
        }
        let handle = handle(text.as_bytes());
        let first = cut(&text, &handle, 0);
        self.texts.insert(handle, text);
        first
    }

    /// The page that `cursor` asks for, `o:4e1f93d1889d@8192`.
    pub(crate) fn more(&self, cursor: &str) -> Result<String, String> {
        let (handle, from) = cursor.split_once('@').unwrap_or((cursor, "0"));
        let text = self.texts.get(handle).ok_or_else(|| {
            format!("there is no text `{handle}` here: it ends with the process, so ask what gave it again")
        })?;
        let from = from.parse().ok().filter(|from| text.is_char_boundary(*from) && *from < text.len());
        Ok(cut(text, handle, from.ok_or("`more` is what the last page ends with")?))
    }

    /// Keep a request, and give its handle.
    pub(crate) fn offer(&mut self, request: Request) -> String {
        let rewrites = request.rewrites.iter();
        let whole: Vec<String> = rewrites
            .map(|(path, r)| format!("{}\0{:?}\0{:?}", path.display(), r.from, r.to))
            .chain([request.json().to_string()])
            .collect();
        let handle = handle(whole.join("\0").as_bytes());
        self.fixes.insert(handle.clone(), request);
        handle
    }

    pub(crate) fn fix(&self, handle: &str) -> Result<Request, String> {
        let kept = self.fixes.get(handle).cloned();
        kept.ok_or_else(|| {
            format!("no reply of this process offers a fix `{handle}`: `test` says what there is to fix")
        })
    }
}

fn handle(bytes: &[u8]) -> String {
    Space::Object.of(Hash(sha256(&[bytes]))).to_string()
}

/// A page of `text`, whole lines where there are any.
fn cut(text: &str, handle: &str, from: usize) -> String {
    let rest = &text[from..];
    if rest.len() <= PAGE {
        return rest.to_string();
    }
    let most = (0..=PAGE).rev().find(|i| rest.is_char_boundary(*i)).unwrap_or(0);
    let end = rest[..most].rfind('\n').map_or(most, |i| i + 1);
    let next = from + end;
    format!("{}[{} bytes more: view {{\"more\":\"{handle}@{next}\"}}]", &rest[..end], text.len() - next)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_pages_of_a_text_are_all_of_it() {
        let mut kept = Kept::default();
        // The last page of the second is just full, and no other comes after it.
        for text in [(0..3000).map(|i| format!("line {i} ö\n")).collect(), "seven..\n".repeat(PAGE / 4)] {
            let (mut page, mut read) = (kept.page(text.clone()), String::new());
            while let Some((shown, more)) = page.split_once("[") {
                read += shown;
                let cursor = more.split('"').nth(3).unwrap();
                page = kept.more(cursor).unwrap();
            }
            assert_eq!(read + &page, text);
        }
        assert_eq!(kept.page("short".into()), "short");
        assert!(kept.more("o:12@4").is_err());
    }
}
