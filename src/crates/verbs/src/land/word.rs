//! The words that the commits of a change have about what is weaker, each a trailer of a message:
//!
//! ```text
//! Weakens: shop.refund: nobody asks for money back after twenty days
//! ```

use super::Weaker;
use crate::git;
use std::path::Path;

/// The trailer that says it.
pub(super) const TRAILER: &str = "Weakens";

/// What stands for a program that nothing could be held against.
pub(super) const ALL: &str = "all";

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// The commit it stands in, `3f2a91c`.
    pub commit: String,
    /// The declaration it is about; or a module, for all that is gone from it.
    pub of: String,
    /// Empty where no reason is given.
    pub why: String,
    /// What it is about is another one since that commit.
    pub is_old: bool,
}

/// Those of the commits since `commit`, in their order.
pub(super) fn since(dir: &Path, commit: &str) -> Result<Vec<Word>, String> {
    let said = git::trailers(dir, commit, TRAILER)?;
    let word = |(commit, text): (String, String)| {
        let (of, why) = text.split_once(':').unwrap_or((&text, ""));
        let [of, why] = [of, why].map(|x| x.trim().trim_matches('`').to_string());
        let why = if is_reason(&why, &of) { why } else { String::new() };
        Word { commit, of, why, is_old: false }
    };
    Ok(said.into_iter().map(word).collect())
}

/// Whether somebody has written `why`: not the `<why>` of the command that `land` prints, nor the name once more.
fn is_reason(why: &str, of: &str) -> bool {
    let bare = why.trim_matches(|c: char| !c.is_alphanumeric());
    let is_placeholder = why.starts_with('<') && why.ends_with('>') && why.matches('<').count() == 1;
    let is_name = bare == of || of.rsplit('.').next() == Some(bare);
    !(bare.is_empty() || bare == "why" || is_placeholder || is_name)
}

/// Give each word to what it is about, the last one where there are several, if that `stands` as it did where the word was
/// said. Those left are about nothing that is weaker, or about what is another one since, or give no reason.
pub(super) fn give(
    weaker: &mut [Weaker],
    words: Vec<Word>,
    stands: &mut dyn FnMut(&Word, &Weaker) -> bool,
) -> Vec<Word> {
    let mut unheard = Vec::new();
    for word in words {
        let (mut is_heard, mut is_old) = (false, false);
        for w in weaker.iter_mut().filter(|w| !word.why.is_empty() && w.is_named(&word.of)) {
            if stands(&word, w) {
                (w.word, is_heard) = (Some(word.clone()), true);
            } else {
                is_old = true;
            }
        }
        if is_old || !is_heard {
            unheard.push(Word { is_old, ..word });
        }
    }
    unheard
}
