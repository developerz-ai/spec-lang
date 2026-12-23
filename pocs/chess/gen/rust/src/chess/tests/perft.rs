//! Module `chess.tests.perft`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R};
use crate::machine::Machine;

/// Test `chess.tests.perft.ways_to_move`, `chess/tests/perft.slg:7`.
pub fn ways_to_move(_m: &mut Machine, t: String, depth: Int) -> R<Int> {
    rt::digest::value("t", &t);
    rt::digest::value("depth", &depth);
    crate::chess::moves::count(&crate::chess::fen::read(&t)?, depth)
}
