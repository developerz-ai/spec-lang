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
    pub why: String,
}

/// Those of the commits since `commit`, in their order.
pub(super) fn since(dir: &Path, commit: &str) -> Result<Vec<Word>, String> {
    let said = git::trailers(dir, commit, TRAILER)?;
    let word = |(commit, text): (String, String)| {
        let (of, why) = text.split_once(':').unwrap_or((&text, ""));
        let [of, why] = [of, why].map(|x| x.trim().trim_matches('`').to_string());
        Word { commit, of, why }
    };
    Ok(said.into_iter().map(word).collect())
}

/// Give each word to what it is about, the last one where there are several. Those left are about nothing that is
/// weaker, or give no reason.
pub(super) fn give(weaker: &mut [Weaker], words: Vec<Word>) -> Vec<Word> {
    let mut unheard = Vec::new();
    for word in words {
        let mut about = weaker.iter_mut().filter(|w| !word.why.is_empty() && w.is_named(&word.of)).peekable();
        if about.peek().is_none() {
            unheard.push(word);
            continue;
        }
        about.for_each(|w| w.word = Some(word.clone()));
    }
    unheard
}
