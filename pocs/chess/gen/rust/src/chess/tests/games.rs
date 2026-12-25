//! Module `chess.tests.games`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// Fn `chess.tests.games.move_of`, `chess/tests/games.slg:12`.
pub fn move_of(m: &mut Machine, t: &str) -> R<crate::chess::moves::Move> {
    Ok(
        match rt::handled(
            rt::catch(|| {
                let tmp1 = m.world.current.clone();
                crate::chess::notation::meant(&tmp1, &crate::chess::game::choices(m)?, t)
            }),
        )? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("Illegal", vec![])),
        },
    )
}

/// Rule `chess.tests.games.play_all`, `chess/tests/games.slg:15`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn play_all(m: &mut Machine, score: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            for t in rt::text::split(score, " ")? {
                let tmp1 = move_of(m, &t)?;
                crate::chess::game::play(m, &tmp1)?;
            }
            Ok(())
        },
    )
}

/// the fool's mate and the scholar's; vectors/games.tsv has the longer ones, for the printed programs
///
/// Test `chess.tests.games.games_of_the_books`, `chess/tests/games.slg:20`.
pub fn games_of_the_books(
    m: &mut Machine,
    score: String,
) -> R<crate::chess::ending::Verdict> {
    rt::digest::value("score", &score);
    play_all(m, &score)?;
    crate::chess::game::verdict(m)
}

/// Test `chess.tests.games.a_move_is_understood_either_way`, `chess/tests/games.slg:27`.
pub fn a_move_is_understood_either_way(m: &mut Machine) -> R<()> {
    play_all(m, "e2e4 e7e5 Nf3 b8c6 f1b5 a6 O-O")?;
    rt::assert(
        rt::list::last(&m.world.past)?.r#move
            == crate::chess::moves::Move::new(4, 6, None)?,
    )?;
    Ok(())
}

/// what may be claimed must be claimed; at the fifth time nobody has to
///
/// Test `chess.tests.games.the_same_position_again`, `chess/tests/games.slg:32`.
pub fn the_same_position_again(m: &mut Machine) -> R<()> {
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("4k1n1/8/8/8/8/8/8/4K1N1 w - - 0 1")?,
    )?;
    play_all(m, "Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1")?;
    let tmp1 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_fail(tmp1, "NothingToClaim", vec![])?;
    let tmp3 = rt::settle(
        rt::catch(|| {
            let tmp2 = Some(Opt::Some(move_of(m, "Nd5")?));
            crate::chess::game::claim_draw(m, tmp2)
        }),
    )?;
    rt::expect_fail(tmp3, "NothingToClaim", vec![])?;
    let back: crate::chess::moves::Move = move_of(m, "Ng8")?;
    let tmp4 = rt::settle(
        crate::chess::game::claim_draw(m, Some(Opt::Some(back.clone()))),
    )?;
    rt::expect_value(tmp4, crate::chess::ending::Reason::Threefold)?;
    rt::assert(
        (crate::chess::game::verdict(m)?
            == (crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::Threefold,
            }))
            && crate::chess::game::choices(m)? == Vec::<crate::chess::moves::Move>::new(),
    )?;
    let tmp5 = rt::settle(crate::chess::game::play(m, &back))?;
    rt::expect_fail(tmp5, "GameOver", vec![])?;
    let tmp6 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_fail(tmp6, "GameOver", vec![])?;
    crate::chess::game::take_back(m)?;
    play_all(m, "Ng1 Ng8")?;
    let tmp7 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_value(tmp7, crate::chess::ending::Reason::Threefold)?;
    crate::chess::game::take_back(m)?;
    play_all(m, "Ng8 Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1")?;
    rt::assert(crate::chess::game::verdict(m)? == crate::chess::ending::Verdict::Open)?;
    play_all(m, "Ng8")?;
    rt::assert(
        crate::chess::game::verdict(m)?
            == (crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::Fivefold,
            }),
    )?;
    Ok(())
}

/// fifty moves are claimed at the hundredth quiet move of the two sides, or with the move that makes it so; a move that is none makes nothing
///
/// Test `chess.tests.games.fifty_moves`, `chess/tests/games.slg:53`.
pub fn fifty_moves(m: &mut Machine) -> R<()> {
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("4k3/8/8/8/8/8/4R3/4K3 b - - 98 80")?,
    )?;
    let away: crate::chess::moves::Move = move_of(m, "Kd7")?;
    let tmp1 = rt::settle(
        crate::chess::game::claim_draw(m, Some(Opt::Some(away.clone()))),
    )?;
    rt::expect_fail(tmp1, "NothingToClaim", vec![])?;
    crate::chess::game::play(m, &away)?;
    let tmp2 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_fail(tmp2, "NothingToClaim", vec![])?;
    let last: crate::chess::moves::Move = move_of(m, "Re3")?;
    let tmp3 = rt::settle(
        rt::catch(|| crate::chess::game::claim_draw(
            m,
            Some(
                Opt::Some(
                    crate::chess::moves::Move::new(
                        Int::from(last.to),
                        Int::from(last.from),
                        None,
                    )?,
                ),
            ),
        )),
    )?;
    rt::expect_fail(tmp3, "Illegal", vec![])?;
    let tmp4 = rt::settle(
        crate::chess::game::claim_draw(m, Some(Opt::Some(last.clone()))),
    )?;
    rt::expect_value(tmp4, crate::chess::ending::Reason::FiftyMoves)?;
    crate::chess::game::take_back(m)?;
    play_all(m, "Kd8 Re3")?;
    let tmp5 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_value(tmp5, crate::chess::ending::Reason::FiftyMoves)?;
    Ok(())
}

/// another game has no past, and one that is over says so whatever the move
///
/// Test `chess.tests.games.nothing_to_take_back`, `chess/tests/games.slg:68`.
pub fn nothing_to_take_back(m: &mut Machine) -> R<()> {
    play_all(m, "f3 e5 g4 Qh4#")?;
    let tmp1 = rt::settle(
        rt::catch(|| crate::chess::game::play(
            m,
            &crate::chess::moves::Move::new(0, 0, None)?,
        )),
    )?;
    rt::expect_fail(tmp1, "GameOver", vec![])?;
    crate::chess::game::set_up(m, crate::chess::game::opening()?)?;
    let tmp2 = rt::settle(crate::chess::game::take_back(m))?;
    rt::expect_fail(tmp2, "NothingToTakeBack", vec![])?;
    Ok(())
}

/// the first of the four times both could still castle: that is not the same position
///
/// Test `chess.tests.games.a_right_that_was_there_once_makes_another_position`, `chess/tests/games.slg:76`.
pub fn a_right_that_was_there_once_makes_another_position(m: &mut Machine) -> R<()> {
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("4k2r/7p/8/8/8/8/7P/4K2R w Kk - 0 1")?,
    )?;
    play_all(m, "Rg1 Rg8 Rh1 Rh8 Rg1 Rg8 Rh1 Rh8")?;
    let tmp1 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_fail(tmp1, "NothingToClaim", vec![])?;
    play_all(m, "Rg1 Rg8 Rh1 Rh8")?;
    let tmp2 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_value(tmp2, crate::chess::ending::Reason::Threefold)?;
    Ok(())
}

/// a passed square nobody can use is no difference; one that can be used is
///
/// Test `chess.tests.games.a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken`, `chess/tests/games.slg:85`.
pub fn a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken(
    m: &mut Machine,
) -> R<()> {
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("4k1n1/8/8/8/8/8/4P3/4K1N1 w - - 0 1")?,
    )?;
    play_all(m, "e4 Nf6 Nf3 Ng8 Ng1 Nf6 Nf3 Ng8 Ng1")?;
    let tmp1 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_value(tmp1, crate::chess::ending::Reason::Threefold)?;
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("4k1n1/3p4/8/4P3/8/8/8/4K1N1 b - - 0 1")?,
    )?;
    play_all(m, "d5 Nf3 Ne7 Ng1 Ng8 Nf3 Ne7 Ng1 Ng8")?;
    let tmp2 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_fail(tmp2, "NothingToClaim", vec![])?;
    play_all(m, "Nf3 Ne7 Ng1 Ng8")?;
    let tmp3 = rt::settle(crate::chess::game::claim_draw(m, None))?;
    rt::expect_value(tmp3, crate::chess::ending::Reason::Threefold)?;
    Ok(())
}

/// nor is one where taking would uncover the king: both pawns leave the rank, and the queen sees it
///
/// Test `chess.tests.games.a_passed_square_the_king_forbids_is_no_difference`, `chess/tests/games.slg:97`.
pub fn a_passed_square_the_king_forbids_is_no_difference(_m: &mut Machine) -> R<()> {
    let passed: crate::chess::position::Position = crate::chess::fen::read(
        "8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1",
    )?;
    let mut tmp1 = passed.clone();
    let tmp2 = Opt::None;
    rt::claim(crate::conform::option_square(&tmp2)?, "field `passed`")?;
    tmp1.passed = tmp2;
    rt::assert(crate::chess::ending::same(&passed, &tmp1)?)?;
    Ok(())
}
