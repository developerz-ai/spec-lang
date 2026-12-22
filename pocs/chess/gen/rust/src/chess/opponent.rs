//! Module `chess.opponent`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// the machine's move, under the same rule as everybody's
///
/// Rule `chess.opponent.answer`, `chess/opponent.slg:8`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn answer(m: &mut Machine, depth: Option<Int>) -> R<crate::chess::moves::Move> {
    rt::undo::atomic(
        m,
        |m| {
            let depth = depth.unwrap_or(2);
            rt::claim(
                crate::conform::depth(&depth)?,
                "argument `depth` of chess.opponent.answer",
            )?;
            let r#move: crate::chess::moves::Move = match rt::handled(
                crate::chess::search::best(&m.world.current, depth),
            )? {
                Some(Opt::Some(x)) => x,
                _ => return Err(rt::fail("GameOver", vec![])),
            };
            crate::chess::game::play(m, &r#move)?;
            Ok(r#move.clone())
        },
    )
}
