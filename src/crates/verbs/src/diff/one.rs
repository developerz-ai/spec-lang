//! One question to a program and to the same one with a change in a body.

use super::answer::{Answer, answers};
use super::ask::Duo;
use super::look::look;
use super::pair::{Pairs, Which};
use crate::Loaded;
use crate::gave::Gave;
use spec_lang_ir::DeclRef;
use spec_lang_testing::Config;
use spec_lang_types::Checked;

/// What came of asking a program and its changed one.
pub(crate) enum Parted {
    /// Nothing was found on which they differ.
    Alike,
    /// Something was, and one of the two gives no answer to it: it is not a value of the type, or there is no end.
    Unsaid,
    /// The smallest question found, and what each of the two does.
    At(Box<[Answer; 2]>),
}

/// The first of `asked`, `fn`s and rules of `program`, that answers differently in `changed`, and to what.
pub(crate) fn parting(
    program: &Loaded<Checked>,
    changed: &Loaded<Checked>,
    asked: &[DeclRef],
    config: Config,
) -> Parted {
    let index = program.index();
    let pairs = Pairs::of([&program.program.prog, &changed.program.prog], index, changed.index());
    let Ok(mut duo) = Duo::of(&pairs, [&program.program, &changed.program], config) else { return Parted::Unsaid };
    let mut nothing = Parted::Alike;
    for d in asked {
        let (Some(there), Some(entry)) = (pairs.there(Which::Old, *d), index.get(*d)) else { continue };
        for found in look(&mut duo, [*d, there], &entry.id, 1, config).found {
            let is_silent = found.apart.gave.iter().any(Gave::is_silent);
            match answers(&duo, &found).filter(|_| !is_silent) {
                Some(both) => return Parted::At(Box::new(both)),
                None => nothing = Parted::Unsaid,
            }
        }
    }
    nothing
}
