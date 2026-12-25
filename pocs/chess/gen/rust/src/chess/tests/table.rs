//! Module `chess.tests.table`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// Fn `chess.tests.table.said`, `chess/tests/table.slg:20`.
pub fn said(t: &str) -> R<String> {
    let p: crate::chess::position::Position = crate::chess::fen::read(t)?;
    crate::chess::render::sentence(
        &p,
        &crate::chess::ending::judge(std::slice::from_ref(&p))?,
    )
}

/// what a command shows: the board as the position has it, and how it stands
///
/// Fn `chess.tests.table.shown`, `chess/tests/table.slg:49`.
pub fn shown(t: &str) -> R<String> {
    Ok(
        rt::list::map(
                &rt::list::concat(
                    &crate::chess::render::lines(&crate::chess::fen::read(t)?)?,
                    &[said(t)?],
                ),
                |line: &String| -> R<String> { Ok(format!("{}\n", line)) },
            )?
            .join(""),
    )
}

/// Test `chess.tests.table.a_board_is_drawn_with_white_below`, `chess/tests/table.slg:11`.
pub fn a_board_is_drawn_with_white_below(_m: &mut Machine) -> R<()> {
    let p: crate::chess::position::Position = crate::chess::fen::read(
        "k6r/7p/8/8/8/8/P7/K6R w - - 0 1",
    )?;
    rt::assert(
        crate::chess::render::lines(&p)?
            == vec![
                String::from("8  k . . . . . . r"),
                String::from("7  . . . . . . . p"),
                String::from("6  . . . . . . . ."),
                String::from("5  . . . . . . . ."),
                String::from("4  . . . . . . . ."),
                String::from("3  . . . . . . . ."),
                String::from("2  P . . . . . . ."),
                String::from("1  K . . . . . . R"),
                String::from("   a b c d e f g h"),
            ],
    )?;
    Ok(())
}

/// Test `chess.tests.table.how_a_position_stands`, `chess/tests/table.slg:25`.
pub fn how_a_position_stands(_m: &mut Machine, t: String) -> R<String> {
    rt::digest::value("t", &t);
    said(&t)
}

/// Test `chess.tests.table.how_a_game_ended`, `chess/tests/table.slg:40`.
pub fn how_a_game_ended(
    _m: &mut Machine,
    by: crate::chess::ending::Reason,
) -> R<String> {
    rt::digest::value("by", &by);
    crate::chess::render::sentence(
        crate::chess::game::opening()?,
        &(crate::chess::ending::Verdict::Draw {
            by: by.clone(),
        }),
    )
}

/// each command shows the board that it leaves, and `show` the position as well
///
/// Test `chess.tests.table.every_command_shows_the_board`, `chess/tests/table.slg:53`.
pub fn every_command_shows_the_board(m: &mut Machine) -> R<()> {
    let start: String = String::from("7k/8/8/8/8/8/P7/K7 w - - 0 1");
    let one: String = String::from("7k/8/8/8/P7/8/8/K7 b - a3 0 1");
    let two: String = String::from("8/6k1/8/8/P7/8/8/K7 w - - 1 2");
    crate::chess::table::new(m, Some(start.clone()))?;
    crate::chess::table::play(m, "a2a4")?;
    crate::chess::table::play(m, "Kg7")?;
    crate::chess::table::back(m)?;
    crate::chess::table::show(m)?;
    rt::assert(
        crate::machine::out_text(m)?
            == format!(
                "{}{}{}{}{}{}\n",
                shown(&start)?,
                shown(&one)?,
                shown(&two)?,
                shown(&one)?,
                shown(&one)?,
                one,
            ),
    )?;
    Ok(())
}

/// a position that no game can stand in is not set up, and the game that was there goes on
///
/// Test `chess.tests.table.no_game_begins_anywhere`, `chess/tests/table.slg:66`.
pub fn no_game_begins_anywhere(m: &mut Machine) -> R<()> {
    crate::chess::table::play(m, "e4")?;
    let tmp1 = rt::settle(
        crate::chess::table::new(m, Some(String::from("4k3/8/8/8/8/8/8/8 w - - 0 1"))),
    )?;
    rt::expect_fail(tmp1, "NotLawful", vec![])?;
    let tmp2 = rt::settle(crate::chess::table::new(m, Some(String::from("hello"))))?;
    rt::expect_fail(tmp2, "NotAPosition", vec![])?;
    rt::assert(rt::int::count(m.world.past.len()) == 1)?;
    Ok(())
}

/// Test `chess.tests.table.a_game_is_written_down`, `chess/tests/table.slg:74`.
pub fn a_game_is_written_down(m: &mut Machine) -> R<()> {
    for m_ in [
        String::from("f3"),
        String::from("e5"),
        String::from("g4"),
        String::from("Qh4#"),
    ] {
        crate::chess::table::play(m, &m_)?;
    }
    let before: Int = rt::text::size(&crate::machine::out_text(m)?);
    crate::chess::table::score(m)?;
    crate::chess::table::moves_of(m, None)?;
    rt::assert(
        rt::text::drop(&crate::machine::out_text(m)?, before)
            == "1. f3\n1... e5\n2. g4\n2... Qh4#\ncheckmate, black wins\n",
    )?;
    let tmp1 = rt::settle(crate::chess::table::play(m, "e4"))?;
    rt::expect_fail(tmp1, "GameOver", vec![])?;
    Ok(())
}

/// what may be played, and not what the king could step into; of the position asked for, however the game here stands
///
/// Test `chess.tests.table.the_moves_of_any_position`, `chess/tests/table.slg:83`.
pub fn the_moves_of_any_position(m: &mut Machine) -> R<()> {
    for m_ in [
        String::from("f3"),
        String::from("e5"),
        String::from("g4"),
        String::from("Qh4#"),
    ] {
        crate::chess::table::play(m, &m_)?;
    }
    let before: Int = rt::text::size(&crate::machine::out_text(m)?);
    crate::chess::table::moves_of(
        m,
        Some(Opt::Some(String::from("7k/8/8/8/8/8/1r5P/K7 w - - 0 1"))),
    )?;
    rt::assert(
        rt::list::sort(
            &rt::text::split(
                &rt::text::drop(&crate::machine::out_text(m)?, before),
                "\n",
            )?,
            false,
        )
            == vec![
                String::from(""),
                String::from("a1b2 Kxb2"),
                String::from("h2h3 h3"),
                String::from("h2h4 h4"),
                String::from("white to move"),
            ],
    )?;
    Ok(())
}

/// Test `chess.tests.table.a_draw_is_claimed_at_the_table`, `chess/tests/table.slg:92`.
pub fn a_draw_is_claimed_at_the_table(m: &mut Machine) -> R<()> {
    let still: String = String::from("3k4/8/8/8/8/8/4R3/4K3 w - - 99 80");
    crate::chess::table::new(m, Some(still.clone()))?;
    let tmp1 = rt::settle(crate::chess::table::claim(m, None))?;
    rt::expect_fail(tmp1, "NothingToClaim", vec![])?;
    crate::chess::table::claim(m, Some(Opt::Some(String::from("Kd1"))))?;
    rt::assert(
        *rt::list::at(
            &rt::list::reversed(&rt::text::split(&crate::machine::out_text(m)?, "\n")?),
            1,
        )? == "draw: fifty moves without a pawn move or a capture",
    )?;
    let before: Int = rt::text::size(&crate::machine::out_text(m)?);
    crate::chess::table::moves_of(m, None)?;
    rt::assert(
        rt::text::drop(&crate::machine::out_text(m)?, before)
            == "draw: fifty moves without a pawn move or a capture\n",
    )?;
    Ok(())
}

/// Test `chess.tests.table.the_machine_at_the_table`, `chess/tests/table.slg:103`.
pub fn the_machine_at_the_table(m: &mut Machine) -> R<()> {
    crate::chess::table::new(
        m,
        Some(String::from("6k1/5ppp/8/8/8/8/8/K3R3 w - - 0 1")),
    )?;
    let before: Int = rt::text::size(&crate::machine::out_text(m)?);
    let mate: String = shown("4R1k1/5ppp/8/8/8/8/8/K7 b - - 1 1")?;
    crate::chess::table::answer(m, None)?;
    rt::assert(
        rt::text::drop(&crate::machine::out_text(m)?, before)
            == format!("Re8#\n{}", mate),
    )?;
    Ok(())
}

/// the count is the one the world agrees on
///
/// Test `chess.tests.table.what_may_be_asked_of_any_position`, `chess/tests/table.slg:111`.
pub fn what_may_be_asked_of_any_position(m: &mut Machine) -> R<()> {
    crate::chess::table::count(m, 2, None)?;
    crate::chess::table::best(
        m,
        1,
        Some(String::from("k7/2Q5/8/8/8/8/8/K7 b - - 0 1")),
    )?;
    crate::chess::table::best(
        m,
        1,
        Some(String::from("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1")),
    )?;
    let lines: Vec<String> = rt::text::split(&crate::machine::out_text(m)?, "\n")?;
    rt::assert(
        rt::list::at(&lines, 0)? == "400" && rt::list::at(&lines, 1)? == "no move"
            && rt::list::at(&lines, 2)?.starts_with("e4d5 "),
    )?;
    Ok(())
}
