//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::BTreeMap;

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Near`
    pub near: Vec<Int>,
    /// `Pick`
    pub pick: Vec<Int>,
    /// `Move`
    pub r#move: Vec<crate::chess::moves::Move>,
    /// `0..=3`
    pub range_0_3: Vec<Int>,
    /// `Lawful`
    pub lawful: Vec<crate::chess::position::Position>,
    /// `0..=12`
    pub range_0_12: Vec<Int>,
    /// `0..=255`
    pub range_0_255: Vec<Int>,
    /// `Square`
    pub square: Vec<Int>,
    /// `Position where lawful(self)`
    pub position_where4: Vec<crate::chess::position::Position>,
    /// `Ply`
    pub ply: Vec<crate::chess::game::Ply>,
    /// `Claim`
    pub claim: Vec<crate::chess::ending::Reason>,
    /// `0..=63`
    pub range_0_63: Vec<Int>,
    /// `Officer`
    pub officer: Vec<crate::chess::board::Kind>,
    /// `Piece`
    pub piece: Vec<crate::chess::board::Piece>,
    /// `Position`
    pub position: Vec<crate::chess::position::Position>,
    /// `Reason where self in [Threefold, FiftyMoves]`
    pub reason_where0: Vec<crate::chess::ending::Reason>,
    /// `Kind where self != Pawn and self != King`
    pub kind_where1: Vec<crate::chess::board::Kind>,
    /// `Int where self >= 0`
    pub int_where2: Vec<Int>,
    /// `Int where self >= 1`
    pub int_where3: Vec<Int>,
    /// `Int`
    pub int: Vec<Int>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_lawful(&world.current, seen);
    see_list_ply(&world.past, seen);
    see_option_claim(&world.claimed, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::Begin { n: x0 } => {
            see_near(x0, seen);
        }
        Event::Step { n: x0 } => {
            see_pick(x0, seen);
        }
        _ => {}
    }
}

/// Every value the constants of `chess.laws.an_ended_game_takes_no_move` hold.
pub fn law_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c9 = crate::chess::fen::OPENING_TEXT.to_string();
    see_text(&c9, seen);
    let c12 = crate::chess::game::opening()?.to_owned();
    see_lawful(&c12, seen);
    let c13 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c13, seen);
    let c14 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c14, seen);
    let c15 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c15, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.a_walk_ends_with_its_move` hold.
pub fn law_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c9 = crate::chess::fen::OPENING_TEXT.to_string();
    see_text(&c9, seen);
    let c12 = crate::chess::game::opening()?.to_owned();
    see_lawful(&c12, seen);
    let c13 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c13, seen);
    let c14 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c14, seen);
    let c15 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c15, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.a_move_and_its_taking_back_is_nothing` hold.
pub fn test_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c9 = crate::chess::fen::OPENING_TEXT.to_string();
    see_text(&c9, seen);
    let c12 = crate::chess::game::opening()?.to_owned();
    see_lawful(&c12, seen);
    let c13 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c13, seen);
    let c14 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c14, seen);
    let c15 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c15, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.no_legal_move_is_left_out` hold.
pub fn test_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.only_knights_jump` hold.
pub fn test_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.a_man_takes_what_it_attacks` hold.
pub fn test_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.what_a_move_leaves_behind` hold.
pub fn test_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.texts_say_one_thing` hold.
pub fn test_6(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.laws.colours_do_not_matter` hold.
pub fn test_7(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::tests::walk::near()?.to_owned();
    see_list_lawful(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.games.games_of_the_books` hold.
pub fn test_8(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c9 = crate::chess::fen::OPENING_TEXT.to_string();
    see_text(&c9, seen);
    let c12 = crate::chess::game::opening()?.to_owned();
    see_lawful(&c12, seen);
    let c13 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c13, seen);
    let c14 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c14, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.opponent.best_move` hold.
pub fn test_15(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    let c13 = crate::chess::search::LOST;
    see_int(&c13, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.perft.ways_to_move` hold.
pub fn test_19(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.reach.an_attacked_square_is_one_a_man_takes_on` hold.
pub fn test_20(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.castling` hold.
pub fn test_21(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.leads_to` hold.
pub fn test_22(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.in_passing` hold.
pub fn test_23(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.pins_and_checks` hold.
pub fn test_24(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.makes_sense` hold.
pub fn test_25(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c11, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.same_position` hold.
pub fn test_26(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.said` hold.
pub fn test_27(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.promotions` hold.
pub fn test_28(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.rules.over` hold.
pub fn test_29(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.table.how_a_position_stands` hold.
pub fn test_31(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c11 = crate::chess::moves::officers()?.to_owned();
    see_list_officer(&c11, seen);
    let c12 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c12, seen);
    Ok(())
}

/// Every value the constants of `chess.tests.table.how_a_game_ended` hold.
pub fn test_32(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::chess::board::straight_steps()?.to_owned();
    see_list_step(&c0, seen);
    let c1 = crate::chess::board::diagonal_steps()?.to_owned();
    see_list_step(&c1, seen);
    let c2 = crate::chess::board::knight_steps()?.to_owned();
    see_list_step(&c2, seen);
    let c3 = crate::chess::board::straights()?.to_owned();
    see_list_list_list_square(&c3, seen);
    let c4 = crate::chess::board::diagonals()?.to_owned();
    see_list_list_list_square(&c4, seen);
    let c5 = crate::chess::board::knights()?.to_owned();
    see_list_list_square(&c5, seen);
    let c6 = crate::chess::board::kings()?.to_owned();
    see_list_list_square(&c6, seen);
    let c7 = crate::chess::board::white_pawns()?.to_owned();
    see_list_list_square(&c7, seen);
    let c8 = crate::chess::board::black_pawns()?.to_owned();
    see_list_list_square(&c8, seen);
    let c9 = crate::chess::fen::OPENING_TEXT.to_string();
    see_text(&c9, seen);
    let c12 = crate::chess::game::opening()?.to_owned();
    see_lawful(&c12, seen);
    let c13 = crate::chess::position::castles()?.to_owned();
    see_list_castle(&c13, seen);
    Ok(())
}

/// A value of `Lawful`, and what it holds.
fn see_lawful(v: &crate::chess::position::Position, seen: &mut Seen<Typed>) {
    seen.of.lawful.push(v.to_owned());
    see_position_where4(v, seen);
}

/// A value of `List[Ply]`, and what it holds.
fn see_list_ply(v: &[crate::chess::game::Ply], seen: &mut Seen<Typed>) {
    for x in v {
        see_ply(x, seen);
    }
}

/// A value of `Option[Claim]`, and what it holds.
fn see_option_claim(v: &Opt<crate::chess::ending::Reason>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_claim(x, seen);
    }
}

/// A value of `Near`, and what it holds.
fn see_near(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.near.push(*v);
    see_range_0_12(v, seen);
}

/// A value of `Pick`, and what it holds.
fn see_pick(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.pick.push(*v);
    see_range_0_255(v, seen);
}

/// A value of `List[Step]`, and what it holds.
fn see_list_step(v: &[crate::chess::board::Step], seen: &mut Seen<Typed>) {
    for x in v {
        see_step(x, seen);
    }
}

/// A value of `List[List[List[Square]]]`, and what it holds.
fn see_list_list_list_square(v: &[Vec<Vec<Int>>], seen: &mut Seen<Typed>) {
    for x in v {
        see_list_list_square(x, seen);
    }
}

/// A value of `List[List[Square]]`, and what it holds.
fn see_list_list_square(v: &[Vec<Int>], seen: &mut Seen<Typed>) {
    for x in v {
        see_list_square(x, seen);
    }
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.texts.push(v.to_owned());
}

/// A value of `List[Officer]`, and what it holds.
fn see_list_officer(v: &[crate::chess::board::Kind], seen: &mut Seen<Typed>) {
    for x in v {
        see_officer(x, seen);
    }
}

/// A value of `List[Castle]`, and what it holds.
fn see_list_castle(v: &[crate::chess::position::Castle], seen: &mut Seen<Typed>) {
    for x in v {
        see_castle(x, seen);
    }
}

/// A value of `List[Lawful]`, and what it holds.
fn see_list_lawful(v: &[crate::chess::position::Position], seen: &mut Seen<Typed>) {
    for x in v {
        see_lawful(x, seen);
    }
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}

/// A value of `Position where lawful(self)`, and what it holds.
fn see_position_where4(v: &crate::chess::position::Position, seen: &mut Seen<Typed>) {
    seen.of.position_where4.push(v.to_owned());
    see_position(v, seen);
}

/// A value of `Ply`, and what it holds.
fn see_ply(v: &crate::chess::game::Ply, seen: &mut Seen<Typed>) {
    seen.of.ply.push(v.to_owned());
    see_lawful(&v.before, seen);
    see_move(&v.r#move, seen);
}

/// A value of `Claim`, and what it holds.
fn see_claim(v: &crate::chess::ending::Reason, seen: &mut Seen<Typed>) {
    seen.of.claim.push(v.to_owned());
    see_reason_where0(v, seen);
}

/// A value of `0..=12`, and what it holds.
fn see_range_0_12(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_12.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=255`, and what it holds.
fn see_range_0_255(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_255.push(*v);
    seen.ints.push(*v);
}

/// A value of `Step`, and what it holds.
fn see_step(v: &crate::chess::board::Step, seen: &mut Seen<Typed>) {
    see_range_minus2_2(&Int::from(v.files), seen);
    see_range_minus2_2(&Int::from(v.ranks), seen);
}

/// A value of `List[Square]`, and what it holds.
fn see_list_square(v: &[Int], seen: &mut Seen<Typed>) {
    for x in v {
        see_square(x, seen);
    }
}

/// A value of `Officer`, and what it holds.
fn see_officer(v: &crate::chess::board::Kind, seen: &mut Seen<Typed>) {
    seen.of.officer.push(v.to_owned());
    see_kind_where1(v, seen);
}

/// A value of `Castle`, and what it holds.
fn see_castle(v: &crate::chess::position::Castle, seen: &mut Seen<Typed>) {
    see_square(&Int::from(v.king), seen);
    see_square(&Int::from(v.king_to), seen);
    see_square(&Int::from(v.rook), seen);
    see_square(&Int::from(v.rook_to), seen);
    see_list_square(&v.empty, seen);
    see_list_square(&v.safe, seen);
}

/// A value of `Position`, and what it holds.
fn see_position(v: &crate::chess::position::Position, seen: &mut Seen<Typed>) {
    seen.of.position.push(v.to_owned());
    see_board(&v.board, seen);
    see_option_square(&v.passed, seen);
    see_int_where2(&v.quiet, seen);
    see_int_where3(&v.round, seen);
}

/// A value of `Move`, and what it holds.
fn see_move(v: &crate::chess::moves::Move, seen: &mut Seen<Typed>) {
    seen.of.r#move.push(v.to_owned());
    see_square(&Int::from(v.from), seen);
    see_square(&Int::from(v.to), seen);
    see_option_officer(&v.promotion, seen);
}

/// A value of `Reason where self in [Threefold, FiftyMoves]`, and what it holds.
fn see_reason_where0(v: &crate::chess::ending::Reason, seen: &mut Seen<Typed>) {
    seen.of.reason_where0.push(v.to_owned());
}

/// A value of `-2..=2`, and what it holds.
fn see_range_minus2_2(v: &Int, seen: &mut Seen<Typed>) {
    seen.ints.push(*v);
}

/// A value of `Square`, and what it holds.
fn see_square(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.square.push(*v);
    see_range_0_63(v, seen);
}

/// A value of `Kind where self != Pawn and self != King`, and what it holds.
fn see_kind_where1(v: &crate::chess::board::Kind, seen: &mut Seen<Typed>) {
    seen.of.kind_where1.push(v.to_owned());
}

/// A value of `Board`, and what it holds.
fn see_board(v: &BTreeMap<Int, crate::chess::board::Piece>, seen: &mut Seen<Typed>) {
    see_map_square_piece(v, seen);
}

/// A value of `Option[Square]`, and what it holds.
fn see_option_square(v: &Opt<Int>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_square(x, seen);
    }
}

/// A value of `Int where self >= 0`, and what it holds.
fn see_int_where2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where2.push(*v);
    see_int(v, seen);
}

/// A value of `Int where self >= 1`, and what it holds.
fn see_int_where3(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where3.push(*v);
    see_int(v, seen);
}

/// A value of `Option[Officer]`, and what it holds.
fn see_option_officer(v: &Opt<crate::chess::board::Kind>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_officer(x, seen);
    }
}

/// A value of `0..=63`, and what it holds.
fn see_range_0_63(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_63.push(*v);
    seen.ints.push(*v);
}

/// A value of `Map[Square, Piece]`, and what it holds.
fn see_map_square_piece(
    v: &BTreeMap<Int, crate::chess::board::Piece>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_square(k, seen);
        see_piece(x, seen);
    }
}

/// A value of `Piece`, and what it holds.
fn see_piece(v: &crate::chess::board::Piece, seen: &mut Seen<Typed>) {
    seen.of.piece.push(v.to_owned());
}
