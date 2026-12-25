//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use std::collections::BTreeMap;

/// The parameters of `chess.laws.an_ended_game_takes_no_move` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::chess::laws::an_ended_game_takes_no_move(
            m,
            t,
        )),
    )
}

/// The parameters of `chess.laws.a_walk_ends_with_its_move` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::chess::laws::a_walk_ends_with_its_move(
            m,
            t,
        )),
    )
}

/// `chess.board.file_of case[0]`.
fn case_0(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::file_of(0))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.board.file_of case[1]`.
fn case_1(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::file_of(7))?;
    rt::digest::reply(&got);
    let want: Int = 7;
    rt::row_value(got, want)
}

/// `chess.board.file_of case[2]`.
fn case_2(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::file_of(60))?;
    rt::digest::reply(&got);
    let want: Int = 4;
    rt::row_value(got, want)
}

/// `chess.board.rank_of case[0]`.
fn case_3(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::rank_of(0))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.board.rank_of case[1]`.
fn case_4(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::rank_of(7))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.board.rank_of case[2]`.
fn case_5(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::rank_of(60))?;
    rt::digest::reply(&got);
    let want: Int = 7;
    rt::row_value(got, want)
}

/// `chess.board.at case[0]`.
fn case_6(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::at(4, 0))?;
    rt::digest::reply(&got);
    let want: Int = 4;
    rt::row_value(got, want)
}

/// `chess.board.at case[1]`.
fn case_7(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::at(0, 7))?;
    rt::digest::reply(&got);
    let want: Int = 56;
    rt::row_value(got, want)
}

/// `chess.board.room case[0]`.
fn case_8(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(0, 1))?;
    rt::digest::reply(&got);
    let want: Int = 7;
    rt::row_value(got, want)
}

/// `chess.board.room case[1]`.
fn case_9(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(5, 2))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `chess.board.room case[2]`.
fn case_10(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(6, 2))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.board.room case[3]`.
fn case_11(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(2, -1))?;
    rt::digest::reply(&got);
    let want: Int = 2;
    rt::row_value(got, want)
}

/// `chess.board.room case[4]`.
fn case_12(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(1, -2))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.board.room case[5]`.
fn case_13(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::board::room(3, 0))?;
    rt::digest::reply(&got);
    let want: Int = 7;
    rt::row_value(got, want)
}

/// `chess.board.line case[0]`.
fn case_14(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::line(0, &crate::chess::board::Step::new(1, 1)?, 7),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = vec![9, 18, 27, 36, 45, 54, 63];
    rt::row_value(got, want)
}

/// `chess.board.line case[1]`.
fn case_15(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::line(6, &crate::chess::board::Step::new(1, 2)?, 1),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = vec![23];
    rt::row_value(got, want)
}

/// `chess.board.line case[2]`.
fn case_16(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::line(7, &crate::chess::board::Step::new(1, 0)?, 7),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = Vec::<Int>::new();
    rt::row_value(got, want)
}

/// `chess.board.pawn_takes case[0]`.
fn case_17(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::pawn_takes(28, &crate::chess::board::Side::White),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = vec![35, 37];
    rt::row_value(got, want)
}

/// `chess.board.pawn_takes case[1]`.
fn case_18(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::pawn_takes(28, &crate::chess::board::Side::Black),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = vec![19, 21];
    rt::row_value(got, want)
}

/// `chess.board.pawn_takes case[2]`.
fn case_19(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::pawn_takes(0, &crate::chess::board::Side::White),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = vec![9];
    rt::row_value(got, want)
}

/// `chess.board.pawn_takes case[3]`.
fn case_20(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::board::pawn_takes(0, &crate::chess::board::Side::Black),
    )?;
    rt::digest::reply(&got);
    let want: Vec<Int> = Vec::<Int>::new();
    rt::row_value(got, want)
}

/// `chess.fen.kind_letter case[0]`.
fn case_21(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::fen::kind_letter(&crate::chess::board::Kind::Knight),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("N");
    rt::row_value(got, want)
}

/// `chess.fen.kind_letter case[1]`.
fn case_22(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::fen::kind_letter(&crate::chess::board::Kind::King),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("K");
    rt::row_value(got, want)
}

/// `chess.fen.square_name case[0]`.
fn case_23(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::square_name(0))?;
    rt::digest::reply(&got);
    let want: String = String::from("a1");
    rt::row_value(got, want)
}

/// `chess.fen.square_name case[1]`.
fn case_24(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::square_name(28))?;
    rt::digest::reply(&got);
    let want: String = String::from("e4");
    rt::row_value(got, want)
}

/// `chess.fen.square_name case[2]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::square_name(63))?;
    rt::digest::reply(&got);
    let want: String = String::from("h8");
    rt::row_value(got, want)
}

/// `chess.fen.read case[0]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 w - - 0 1"))?;
    rt::digest::reply(&got);
    let want: crate::chess::position::Position = crate::chess::position::Position::new(
        BTreeMap::<Int, crate::chess::board::Piece>::new(),
        crate::chess::board::Side::White,
        None,
        None,
        None,
        None,
    )?;
    rt::row_value(got, want)
}

/// `chess.fen.read case[1]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/k6K b - - 3 40"))?;
    rt::digest::reply(&got);
    let want: crate::chess::position::Position = crate::chess::position::Position::new(
        rt::map_of(
            vec![
                (
                    0,
                    crate::chess::board::Piece {
                        side: crate::chess::board::Side::Black,
                        kind: crate::chess::board::Kind::King,
                    },
                ),
                (
                    7,
                    crate::chess::board::Piece {
                        side: crate::chess::board::Side::White,
                        kind: crate::chess::board::Kind::King,
                    },
                ),
            ],
        ),
        crate::chess::board::Side::Black,
        None,
        None,
        Some(3),
        Some(40),
    )?;
    rt::row_value(got, want)
}

/// `chess.fen.read case[2]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/9 w - - 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[3]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/7 w - - 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[4]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/44/71 w - - 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[5]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 x - - 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[6]`.
fn case_32(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 w - - 00 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[7]`.
fn case_33(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 w - - 0 0"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[8]`.
fn case_34(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 w - i9 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// `chess.fen.read case[9]`.
fn case_35(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::fen::read("8/8/8/8/8/8/8/8 w -"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAPosition", vec![])
}

/// Arguments of `chess.laws.a_move_and_its_taking_back_is_nothing` drawn from its parameters' types.
fn draw_39(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::a_move_and_its_taking_back_is_nothing(
            m,
            a0,
            a1,
        )),
    )
}

/// Arguments of `chess.laws.no_legal_move_is_left_out` drawn from its parameters' types.
fn draw_40(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    let a2 = crate::draw::r#move(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::no_legal_move_is_left_out(
            m,
            a0,
            a1,
            a2,
        )),
    )
}

/// Arguments of `chess.laws.only_knights_jump` drawn from its parameters' types.
fn draw_41(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(Box::new(move |m: &mut Machine| crate::chess::laws::only_knights_jump(m, a0, a1)))
}

/// Arguments of `chess.laws.a_man_takes_what_it_attacks` drawn from its parameters' types.
fn draw_42(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::a_man_takes_what_it_attacks(
            m,
            a0,
            a1,
        )),
    )
}

/// Arguments of `chess.laws.what_a_move_leaves_behind` drawn from its parameters' types.
fn draw_43(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::what_a_move_leaves_behind(
            m,
            a0,
            a1,
        )),
    )
}

/// Arguments of `chess.laws.texts_say_one_thing` drawn from its parameters' types.
fn draw_44(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::texts_say_one_thing(
            m,
            a0,
            a1,
        )),
    )
}

/// Arguments of `chess.laws.colours_do_not_matter` drawn from its parameters' types.
fn draw_45(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::near(m, draw)?;
    let a1 = crate::draw::pick(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::laws::colours_do_not_matter(
            m,
            a0,
            a1,
        )),
    )
}

/// `chess.notation.by_squares case[0]`.
fn case_46(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::notation::by_squares(
            &crate::chess::moves::Move::new(12, 28, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("e2e4");
    rt::row_value(got, want)
}

/// `chess.notation.by_squares case[1]`.
fn case_47(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::notation::by_squares(
            &crate::chess::moves::Move::new(
                52,
                60,
                Some(Opt::Some(crate::chess::board::Kind::Queen)),
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("e7e8q");
    rt::row_value(got, want)
}

/// `chess.notation.by_squares case[2]`.
fn case_48(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::chess::notation::by_squares(&crate::chess::moves::Move::new(4, 6, None)?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("e1g1");
    rt::row_value(got, want)
}

/// `chess.search.middle case[0]`.
fn case_49(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::search::middle(0))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.search.middle case[1]`.
fn case_50(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::search::middle(27))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `chess.search.middle case[2]`.
fn case_51(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::search::middle(7))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `chess.search.middle case[3]`.
fn case_52(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::chess::search::middle(18))?;
    rt::digest::reply(&got);
    let want: Int = 2;
    rt::row_value(got, want)
}

/// `chess.tests.games.games_of_the_books case[0]`: the row's values.
fn case_53(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("f3 e5 g4 Qh4#");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::games::games_of_the_books(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Mate {
                winner: crate::chess::board::Side::Black,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.games.games_of_the_books case[1]`: the row's values.
fn case_54(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("e4 e5 Qh5 Nc6 Bc4 Nf6 Qxf7#");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::games::games_of_the_books(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Mate {
                winner: crate::chess::board::Side::White,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.opponent.best_move case[0]`: the row's values.
fn case_62(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("6k1/5ppp/8/8/8/8/8/K3R3 w - - 0 1");
    let a1 = 2;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::opponent::best_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Re8#");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.opponent.best_move case[1]`: the row's values.
fn case_63(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("6k1/5ppp/8/8/8/8/5PPP/4r1K1 w - - 0 1");
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::opponent::best_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("none");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.opponent.best_move case[2]`: the row's values.
fn case_64(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("7k/8/5K2/8/8/8/8/6Q1 w - - 0 1");
    let a1 = 2;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::opponent::best_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Qg7#");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.opponent.best_move case[3]`: the row's values.
fn case_65(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1");
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::opponent::best_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("exd5");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.opponent.best_move case[4]`: the row's values.
fn case_66(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/2p5/3q4/8/8/8/3R4/4K3 w - - 0 1");
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::opponent::best_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Rxd6");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[0]`: the row's values.
fn case_70(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    let a1 = 0;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 1;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[1]`: the row's values.
fn case_71(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 20;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[2]`: the row's values.
fn case_72(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    );
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 48;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[3]`: the row's values.
fn case_73(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1");
    let a1 = 2;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 191;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[4]`: the row's values.
fn case_74(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from(
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    );
    let a1 = 2;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 264;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[5]`: the row's values.
fn case_75(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8");
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 44;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.perft.ways_to_move case[6]`: the row's values.
fn case_76(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from(
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    );
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::perft::ways_to_move(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: Int = 46;
            rt::row_value(got, want)
        }),
    )
}

/// Arguments of `chess.tests.reach.an_attacked_square_is_one_a_man_takes_on` drawn from its parameters' types.
fn draw_77(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::board(m, draw)?;
    let a1 = crate::draw::side(m, draw)?;
    let a2 = crate::draw::range_0_3(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::chess::tests::reach::an_attacked_square_is_one_a_man_takes_on(
            m,
            a0,
            a1,
            a2,
        )),
    )
}

/// `chess.tests.rules.castling case[0]`: the row's values.
fn case_78(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[1]`: the row's values.
fn case_79(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    let a1 = String::from("e1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[2]`: the row's values.
fn case_80(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w kq - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[3]`: the row's values.
fn case_81(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/4r3/R3K2R w KQ - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[4]`: the row's values.
fn case_82(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/5r2/8/R3K2R w KQ - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[5]`: the row's values.
fn case_83(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/6r1/8/R3K2R w KQ - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[6]`: the row's values.
fn case_84(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/7r/8/R3K2R w KQ - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[7]`: the row's values.
fn case_85(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/1r6/8/R3K2R w KQ - 0 1");
    let a1 = String::from("e1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.castling case[8]`: the row's values.
fn case_86(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/RN2K2R w KQ - 0 1");
    let a1 = String::from("e1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::castling(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[0]`: the row's values.
fn case_87(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 3 7");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("r3k2r/8/8/8/8/8/8/R4RK1 b kq - 4 7");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[1]`: the row's values.
fn case_88(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 3 7");
    let a1 = String::from("e1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("r3k2r/8/8/8/8/8/8/2KR3R b kq - 4 7");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[2]`: the row's values.
fn case_89(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 3 7");
    let a1 = String::from("e8g8");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("r4rk1/8/8/8/8/8/8/R3K2R w KQ - 4 8");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[3]`: the row's values.
fn case_90(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 3 7");
    let a1 = String::from("e8c8");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("2kr3r/8/8/8/8/8/8/R3K2R w KQ - 4 8");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[4]`: the row's values.
fn case_91(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 3 7");
    let a1 = String::from("a1a8");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("R3k2r/8/8/8/8/8/8/4K2R b Kk - 0 7");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[5]`: the row's values.
fn case_92(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/4P3/4K3 w - - 5 9");
    let a1 = String::from("e2e4");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("4k3/8/8/8/4P3/8/8/4K3 b - e3 0 9");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[6]`: the row's values.
fn case_93(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 9");
    let a1 = String::from("e5d6");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("4k3/8/3P4/8/8/8/8/4K3 b - - 0 9");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.leads_to case[7]`: the row's values.
fn case_94(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/P7/8/8/8/8/8/4K3 w - - 0 1");
    let a1 = String::from("a7a8n");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::leads_to(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("N3k3/8/8/8/8/8/8/4K3 b - - 0 1");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.in_passing case[0]`: the row's values.
fn case_95(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    let a1 = String::from("e5d6");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::in_passing(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.in_passing case[1]`: the row's values.
fn case_96(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1");
    let a1 = String::from("e5d6");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::in_passing(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.in_passing case[2]`: the row's values.
fn case_97(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("8/8/8/K2pP2r/8/8/8/4k3 w - d6 0 1");
    let a1 = String::from("e5d6");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::in_passing(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.in_passing case[3]`: the row's values.
fn case_98(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1");
    let a1 = String::from("e4d3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::in_passing(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.in_passing case[4]`: the row's values.
fn case_99(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("8/8/8/2k5/3Pp3/8/8/4K3 b - d3 0 1");
    let a1 = String::from("e4d3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::in_passing(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[0]`: the row's values.
fn case_100(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1");
    let a1 = String::from("e2e8");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[1]`: the row's values.
fn case_101(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4r1k1/8/8/8/8/8/4R3/4K3 w - - 0 1");
    let a1 = String::from("e2d2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[2]`: the row's values.
fn case_102(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4r1k1/8/8/8/8/8/4N3/4K3 w - - 0 1");
    let a1 = String::from("e2c3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[3]`: the row's values.
fn case_103(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/4r3/8/8/4K3 w - - 0 1");
    let a1 = String::from("e1e2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[4]`: the row's values.
fn case_104(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/4r3/8/8/4K3/8 w - - 0 1");
    let a1 = String::from("e2e1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.pins_and_checks case[5]`: the row's values.
fn case_105(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/3rr3/4K3 w - - 0 1");
    let a1 = String::from("e1d2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::rules::pins_and_checks(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[0]`: the row's values.
fn case_106(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K2R w K d6 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[1]`: the row's values.
fn case_107(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/8 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[2]`: the row's values.
fn case_108(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("8/8/8/8/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[3]`: the row's values.
fn case_109(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/1P6/P3K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[4]`: the row's values.
fn case_110(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1p2k3/8/8/8/8/8/1P6/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[5]`: the row's values.
fn case_111(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4K2R w KQ - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[6]`: the row's values.
fn case_112(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/4K3/7R w K - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[7]`: the row's values.
fn case_113(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4RK2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[8]`: the row's values.
fn case_114(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/4P3/3p4/8/8/4K3 w - d5 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[9]`: the row's values.
fn case_115(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/3n4/3pP3/8/8/8/4K3 w - d6 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[10]`: the row's values.
fn case_116(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/3n4/8/3pP3/8/8/8/4K3 w - d6 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.makes_sense case[11]`: the row's values.
fn case_117(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3PP3/8/8/8/4K3 w - d6 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::makes_sense(m, a0))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.same_position case[0]`: the row's values.
fn case_118(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
    let a1 = String::from("4k3/8/8/8/8/8/8/R3K3 w Q - 8 5");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::same_position(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.same_position case[1]`: the row's values.
fn case_119(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
    let a1 = String::from("4k3/8/8/8/8/8/8/R3K3 b Q - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::same_position(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.same_position case[2]`: the row's values.
fn case_120(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
    let a1 = String::from("4k3/8/8/8/8/8/8/R3K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::same_position(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.same_position case[3]`: the row's values.
fn case_121(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    let a1 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::same_position(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = false;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.same_position case[4]`: the row's values.
fn case_122(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1");
    let a1 = String::from("4k3/8/8/3p4/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::same_position(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: bool = true;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[0]`: the row's values.
fn case_123(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("O-O");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[1]`: the row's values.
fn case_124(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    let a1 = String::from("e1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("O-O-O");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[2]`: the row's values.
fn case_125(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("5k2/8/8/8/8/8/8/4K2R w K - 0 1");
    let a1 = String::from("e1g1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("O-O+");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[3]`: the row's values.
fn case_126(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/Q3K3 w - - 0 1");
    let a1 = String::from("a1c1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Qc1");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[4]`: the row's values.
fn case_127(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/Q3K3 w - - 0 1");
    let a1 = String::from("e1e2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Ke2");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[5]`: the row's values.
fn case_128(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1k6/8/8/8/4Q2Q/8/8/K6Q w - - 0 1");
    let a1 = String::from("e4e1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Qee1");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[6]`: the row's values.
fn case_129(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1k6/8/8/8/4Q2Q/8/8/K6Q w - - 0 1");
    let a1 = String::from("h1e1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Q1e1");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[7]`: the row's values.
fn case_130(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1k6/8/8/8/4Q2Q/8/8/K6Q w - - 0 1");
    let a1 = String::from("h4e1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("Qh4e1");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[8]`: the row's values.
fn case_131(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    let a1 = String::from("e5d6");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("exd6");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.said case[9]`: the row's values.
fn case_132(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/P7/8/8/8/8/8/4K3 w - - 0 1");
    let a1 = String::from("a7a8q");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::said(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: String = String::from("a8=Q+");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.promotions case[0]`: the row's values.
fn case_133(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/P7/8/8/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::promotions(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = vec![
                String::from("a7a8b"),
                String::from("a7a8n"),
                String::from("a7a8q"),
                String::from("a7a8r"),
            ];
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.promotions case[1]`: the row's values.
fn case_134(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::promotions(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = vec![
                String::from("a7a8b"),
                String::from("a7a8n"),
                String::from("a7a8q"),
                String::from("a7a8r"),
                String::from("a7b8b"),
                String::from("a7b8n"),
                String::from("a7b8q"),
                String::from("a7b8r"),
            ];
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[0]`: the row's values.
fn case_135(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from(
        "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
    );
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Mate {
                winner: crate::chess::board::Side::Black,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[1]`: the row's values.
fn case_136(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::Stalemate,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[2]`: the row's values.
fn case_137(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("7k/6Q1/6K1/8/8/8/8/8 b - - 150 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Mate {
                winner: crate::chess::board::Side::White,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[3]`: the row's values.
fn case_138(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4KQ2 b - - 150 99");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::SeventyFiveMoves,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[4]`: the row's values.
fn case_139(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4KQ2 b - - 149 99");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[5]`: the row's values.
fn case_140(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::DeadPosition,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[6]`: the row's values.
fn case_141(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4KB2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::DeadPosition,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[7]`: the row's values.
fn case_142(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4kb2/8/8/8/8/8/8/4KB2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[8]`: the row's values.
fn case_143(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("2b1k3/8/8/8/8/8/8/4KB2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::DeadPosition,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[9]`: the row's values.
fn case_144(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/3NKN2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[10]`: the row's values.
fn case_145(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4KN2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Draw {
                by: crate::chess::ending::Reason::DeadPosition,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[11]`: the row's values.
fn case_146(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4kn2/8/8/8/8/8/8/4KB2 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[12]`: the row's values.
fn case_147(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4kn2/8/8/8/8/8/8/2B1K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.rules.over case[13]`: the row's values.
fn case_148(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::rules::over(m, a0))?;
            rt::digest::row(m, &got);
            let want: crate::chess::ending::Verdict = crate::chess::ending::Verdict::Open;
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[0]`: the row's values.
fn case_150(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/7p/8/8/8/8/P7/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("white to move");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[1]`: the row's values.
fn case_151(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/7p/8/8/8/8/P7/4K3 b - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("black to move");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[2]`: the row's values.
fn case_152(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/7p/8/8/8/8/P3r3/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("white is in check");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[3]`: the row's values.
fn case_153(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from(
        "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
    );
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("checkmate, black wins");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[4]`: the row's values.
fn case_154(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("R5k1/5ppp/8/8/8/8/8/K7 b - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("checkmate, white wins");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[5]`: the row's values.
fn case_155(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("k7/2Q5/8/8/8/8/8/K7 b - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("draw: stalemate");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[6]`: the row's values.
fn case_156(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("draw: neither side can mate");
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_position_stands case[7]`: the row's values.
fn case_157(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("4k3/8/8/8/8/8/4R3/4K3 b - - 150 120");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::chess::tests::table::how_a_position_stands(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from(
                "draw: seventy-five moves without a pawn move or a capture",
            );
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_game_ended case[0]`: the row's values.
fn case_158(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::chess::ending::Reason::Threefold;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::table::how_a_game_ended(m, a0))?;
            rt::digest::row(m, &got);
            let want: String = String::from(
                "draw: the third time this position is on the board",
            );
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_game_ended case[1]`: the row's values.
fn case_159(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::chess::ending::Reason::Fivefold;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::table::how_a_game_ended(m, a0))?;
            rt::digest::row(m, &got);
            let want: String = String::from(
                "draw: the fifth time this position is on the board",
            );
            rt::row_value(got, want)
        }),
    )
}

/// `chess.tests.table.how_a_game_ended case[2]`: the row's values.
fn case_160(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::chess::ending::Reason::FiftyMoves;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::chess::tests::table::how_a_game_ended(m, a0))?;
            rt::digest::row(m, &got);
            let want: String = String::from(
                "draw: fifty moves without a pawn move or a capture",
            );
            rt::row_value(got, want)
        }),
    )
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "chess.laws.a_walk_begins_where_it_says",
        has_params: false,
        given: &[],
        run: crate::chess::laws::a_walk_begins_where_it_says,
    },
    TestDecl {
        name: "chess.laws.a_move_and_its_taking_back_is_nothing",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.no_legal_move_is_left_out",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.only_knights_jump",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.a_man_takes_what_it_attacks",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.what_a_move_leaves_behind",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.texts_say_one_thing",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.laws.colours_do_not_matter",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.games.games_of_the_books",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.games.a_move_is_understood_either_way",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::a_move_is_understood_either_way,
    },
    TestDecl {
        name: "chess.tests.games.the_same_position_again",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::the_same_position_again,
    },
    TestDecl {
        name: "chess.tests.games.fifty_moves",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::fifty_moves,
    },
    TestDecl {
        name: "chess.tests.games.nothing_to_take_back",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::nothing_to_take_back,
    },
    TestDecl {
        name: "chess.tests.games.a_right_that_was_there_once_makes_another_position",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::a_right_that_was_there_once_makes_another_position,
    },
    TestDecl {
        name: "chess.tests.games.a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken,
    },
    TestDecl {
        name: "chess.tests.games.a_passed_square_the_king_forbids_is_no_difference",
        has_params: false,
        given: &[],
        run: crate::chess::tests::games::a_passed_square_the_king_forbids_is_no_difference,
    },
    TestDecl {
        name: "chess.tests.opponent.best_move",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.opponent.leaving_moves_out_changes_nothing",
        has_params: false,
        given: &[],
        run: crate::chess::tests::opponent::leaving_moves_out_changes_nothing,
    },
    TestDecl {
        name: "chess.tests.opponent.the_first_capture_is_not_the_last_word",
        has_params: false,
        given: &[],
        run: crate::chess::tests::opponent::the_first_capture_is_not_the_last_word,
    },
    TestDecl {
        name: "chess.tests.opponent.the_machine_plays",
        has_params: false,
        given: &[],
        run: crate::chess::tests::opponent::the_machine_plays,
    },
    TestDecl {
        name: "chess.tests.perft.ways_to_move",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.reach.an_attacked_square_is_one_a_man_takes_on",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.castling",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.leads_to",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.in_passing",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.pins_and_checks",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.makes_sense",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.same_position",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.said",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.promotions",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.rules.over",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.table.a_board_is_drawn_with_white_below",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::a_board_is_drawn_with_white_below,
    },
    TestDecl {
        name: "chess.tests.table.how_a_position_stands",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.table.how_a_game_ended",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "chess.tests.table.every_command_shows_the_board",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::every_command_shows_the_board,
    },
    TestDecl {
        name: "chess.tests.table.no_game_begins_anywhere",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::no_game_begins_anywhere,
    },
    TestDecl {
        name: "chess.tests.table.a_game_is_written_down",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::a_game_is_written_down,
    },
    TestDecl {
        name: "chess.tests.table.the_moves_of_any_position",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::the_moves_of_any_position,
    },
    TestDecl {
        name: "chess.tests.table.a_draw_is_claimed_at_the_table",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::a_draw_is_claimed_at_the_table,
    },
    TestDecl {
        name: "chess.tests.table.the_machine_at_the_table",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::the_machine_at_the_table,
    },
    TestDecl {
        name: "chess.tests.table.what_may_be_asked_of_any_position",
        has_params: false,
        given: &[],
        run: crate::chess::tests::table::what_may_be_asked_of_any_position,
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "chess.laws.an_ended_game_takes_no_move",
        given: &[],
        traced: &[17, 18],
        start: &[17, 18],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                12,
                16,
                56,
                57,
                58,
                59,
                60,
                61,
                62,
                63,
                64,
                150,
                255,
            ],
            texts: &[
                " ",
                "-",
                "/",
                "1",
                "11111111",
                "B",
                "K",
                "N",
                "P",
                "Q",
                "R",
                "abcdefgh",
                "b",
                "k",
                "q",
                "w",
            ],
            consts: crate::seen::law_0,
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "chess.laws.a_walk_ends_with_its_move",
        given: &[],
        traced: &[17, 18],
        start: &[17, 18],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                12,
                16,
                56,
                57,
                58,
                59,
                60,
                61,
                62,
                63,
                64,
                150,
                255,
            ],
            texts: &[
                " ",
                "-",
                "/",
                "1",
                "11111111",
                "B",
                "K",
                "N",
                "P",
                "Q",
                "R",
                "abcdefgh",
                "b",
                "k",
                "q",
                "w",
            ],
            consts: crate::seen::law_1,
            ..Mentions::NONE
        },
        draw: law_1,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "chess.board.file_of case[0]",
        what: What::Case(case_0),
    },
    Check {
        name: "chess.board.file_of case[1]",
        what: What::Case(case_1),
    },
    Check {
        name: "chess.board.file_of case[2]",
        what: What::Case(case_2),
    },
    Check {
        name: "chess.board.rank_of case[0]",
        what: What::Case(case_3),
    },
    Check {
        name: "chess.board.rank_of case[1]",
        what: What::Case(case_4),
    },
    Check {
        name: "chess.board.rank_of case[2]",
        what: What::Case(case_5),
    },
    Check {
        name: "chess.board.at case[0]",
        what: What::Case(case_6),
    },
    Check {
        name: "chess.board.at case[1]",
        what: What::Case(case_7),
    },
    Check {
        name: "chess.board.room case[0]",
        what: What::Case(case_8),
    },
    Check {
        name: "chess.board.room case[1]",
        what: What::Case(case_9),
    },
    Check {
        name: "chess.board.room case[2]",
        what: What::Case(case_10),
    },
    Check {
        name: "chess.board.room case[3]",
        what: What::Case(case_11),
    },
    Check {
        name: "chess.board.room case[4]",
        what: What::Case(case_12),
    },
    Check {
        name: "chess.board.room case[5]",
        what: What::Case(case_13),
    },
    Check {
        name: "chess.board.line case[0]",
        what: What::Case(case_14),
    },
    Check {
        name: "chess.board.line case[1]",
        what: What::Case(case_15),
    },
    Check {
        name: "chess.board.line case[2]",
        what: What::Case(case_16),
    },
    Check {
        name: "chess.board.pawn_takes case[0]",
        what: What::Case(case_17),
    },
    Check {
        name: "chess.board.pawn_takes case[1]",
        what: What::Case(case_18),
    },
    Check {
        name: "chess.board.pawn_takes case[2]",
        what: What::Case(case_19),
    },
    Check {
        name: "chess.board.pawn_takes case[3]",
        what: What::Case(case_20),
    },
    Check {
        name: "chess.fen.kind_letter case[0]",
        what: What::Case(case_21),
    },
    Check {
        name: "chess.fen.kind_letter case[1]",
        what: What::Case(case_22),
    },
    Check {
        name: "chess.fen.square_name case[0]",
        what: What::Case(case_23),
    },
    Check {
        name: "chess.fen.square_name case[1]",
        what: What::Case(case_24),
    },
    Check {
        name: "chess.fen.square_name case[2]",
        what: What::Case(case_25),
    },
    Check {
        name: "chess.fen.read case[0]",
        what: What::Case(case_26),
    },
    Check {
        name: "chess.fen.read case[1]",
        what: What::Case(case_27),
    },
    Check {
        name: "chess.fen.read case[2]",
        what: What::Case(case_28),
    },
    Check {
        name: "chess.fen.read case[3]",
        what: What::Case(case_29),
    },
    Check {
        name: "chess.fen.read case[4]",
        what: What::Case(case_30),
    },
    Check {
        name: "chess.fen.read case[5]",
        what: What::Case(case_31),
    },
    Check {
        name: "chess.fen.read case[6]",
        what: What::Case(case_32),
    },
    Check {
        name: "chess.fen.read case[7]",
        what: What::Case(case_33),
    },
    Check {
        name: "chess.fen.read case[8]",
        what: What::Case(case_34),
    },
    Check {
        name: "chess.fen.read case[9]",
        what: What::Case(case_35),
    },
    Check {
        name: "chess.laws.an_ended_game_takes_no_move",
        what: What::Law(0),
    },
    Check {
        name: "chess.laws.a_walk_ends_with_its_move",
        what: What::Law(1),
    },
    Check {
        name: "chess.laws.a_walk_begins_where_it_says",
        what: What::Test(0),
    },
    Check {
        name: "chess.laws.a_move_and_its_taking_back_is_nothing",
        what: What::Property {
            test: 1,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    150,
                    255,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_1,
                ..Mentions::NONE
            },
            draw: draw_39,
        },
    },
    Check {
        name: "chess.laws.no_legal_move_is_left_out",
        what: What::Property {
            test: 2,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    255,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_2,
                ..Mentions::NONE
            },
            draw: draw_40,
        },
    },
    Check {
        name: "chess.laws.only_knights_jump",
        what: What::Property {
            test: 3,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    255,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_3,
                ..Mentions::NONE
            },
            draw: draw_41,
        },
    },
    Check {
        name: "chess.laws.a_man_takes_what_it_attacks",
        what: What::Property {
            test: 4,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    255,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_4,
                ..Mentions::NONE
            },
            draw: draw_42,
        },
    },
    Check {
        name: "chess.laws.what_a_move_leaves_behind",
        what: What::Property {
            test: 5,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    255,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_5,
                ..Mentions::NONE
            },
            draw: draw_43,
        },
    },
    Check {
        name: "chess.laws.texts_say_one_thing",
        what: What::Property {
            test: 6,
            mentions: Mentions {
                ints: &[
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    255,
                ],
                texts: &[
                    " ",
                    "#",
                    "+",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "=",
                    "B",
                    "K",
                    "N",
                    "O-O",
                    "O-O-O",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                    "x",
                ],
                consts: crate::seen::test_6,
                ..Mentions::NONE
            },
            draw: draw_44,
        },
    },
    Check {
        name: "chess.laws.colours_do_not_matter",
        what: What::Property {
            test: 7,
            mentions: Mentions {
                ints: &[
                    -10,
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    12,
                    16,
                    56,
                    57,
                    58,
                    59,
                    60,
                    61,
                    62,
                    63,
                    64,
                    100,
                    255,
                    320,
                    330,
                    500,
                    900,
                ],
                texts: &[
                    " ",
                    "-",
                    "/",
                    "1",
                    "11111111",
                    "B",
                    "K",
                    "N",
                    "P",
                    "Q",
                    "R",
                    "abcdefgh",
                    "b",
                    "k",
                    "q",
                    "w",
                ],
                consts: crate::seen::test_7,
                ..Mentions::NONE
            },
            draw: draw_45,
        },
    },
    Check {
        name: "chess.notation.by_squares case[0]",
        what: What::Case(case_46),
    },
    Check {
        name: "chess.notation.by_squares case[1]",
        what: What::Case(case_47),
    },
    Check {
        name: "chess.notation.by_squares case[2]",
        what: What::Case(case_48),
    },
    Check {
        name: "chess.search.middle case[0]",
        what: What::Case(case_49),
    },
    Check {
        name: "chess.search.middle case[1]",
        what: What::Case(case_50),
    },
    Check {
        name: "chess.search.middle case[2]",
        what: What::Case(case_51),
    },
    Check {
        name: "chess.search.middle case[3]",
        what: What::Case(case_52),
    },
    Check {
        name: "chess.tests.games.games_of_the_books case[0]",
        what: What::TestCase {
            test: 8,
            args: case_53,
        },
    },
    Check {
        name: "chess.tests.games.games_of_the_books case[1]",
        what: What::TestCase {
            test: 8,
            args: case_54,
        },
    },
    Check {
        name: "chess.tests.games.a_move_is_understood_either_way",
        what: What::Test(9),
    },
    Check {
        name: "chess.tests.games.the_same_position_again",
        what: What::Test(10),
    },
    Check {
        name: "chess.tests.games.fifty_moves",
        what: What::Test(11),
    },
    Check {
        name: "chess.tests.games.nothing_to_take_back",
        what: What::Test(12),
    },
    Check {
        name: "chess.tests.games.a_right_that_was_there_once_makes_another_position",
        what: What::Test(13),
    },
    Check {
        name: "chess.tests.games.a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken",
        what: What::Test(14),
    },
    Check {
        name: "chess.tests.games.a_passed_square_the_king_forbids_is_no_difference",
        what: What::Test(15),
    },
    Check {
        name: "chess.tests.opponent.best_move case[0]",
        what: What::TestCase {
            test: 16,
            args: case_62,
        },
    },
    Check {
        name: "chess.tests.opponent.best_move case[1]",
        what: What::TestCase {
            test: 16,
            args: case_63,
        },
    },
    Check {
        name: "chess.tests.opponent.best_move case[2]",
        what: What::TestCase {
            test: 16,
            args: case_64,
        },
    },
    Check {
        name: "chess.tests.opponent.best_move case[3]",
        what: What::TestCase {
            test: 16,
            args: case_65,
        },
    },
    Check {
        name: "chess.tests.opponent.best_move case[4]",
        what: What::TestCase {
            test: 16,
            args: case_66,
        },
    },
    Check {
        name: "chess.tests.opponent.leaving_moves_out_changes_nothing",
        what: What::Test(17),
    },
    Check {
        name: "chess.tests.opponent.the_first_capture_is_not_the_last_word",
        what: What::Test(18),
    },
    Check {
        name: "chess.tests.opponent.the_machine_plays",
        what: What::Test(19),
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[0]",
        what: What::TestCase {
            test: 20,
            args: case_70,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[1]",
        what: What::TestCase {
            test: 20,
            args: case_71,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[2]",
        what: What::TestCase {
            test: 20,
            args: case_72,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[3]",
        what: What::TestCase {
            test: 20,
            args: case_73,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[4]",
        what: What::TestCase {
            test: 20,
            args: case_74,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[5]",
        what: What::TestCase {
            test: 20,
            args: case_75,
        },
    },
    Check {
        name: "chess.tests.perft.ways_to_move case[6]",
        what: What::TestCase {
            test: 20,
            args: case_76,
        },
    },
    Check {
        name: "chess.tests.reach.an_attacked_square_is_one_a_man_takes_on",
        what: What::Property {
            test: 21,
            mentions: Mentions {
                ints: &[-2, -1, 0, 1, 2, 3, 7, 8, 63],
                consts: crate::seen::test_21,
                ..Mentions::NONE
            },
            draw: draw_77,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[0]",
        what: What::TestCase {
            test: 22,
            args: case_78,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[1]",
        what: What::TestCase {
            test: 22,
            args: case_79,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[2]",
        what: What::TestCase {
            test: 22,
            args: case_80,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[3]",
        what: What::TestCase {
            test: 22,
            args: case_81,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[4]",
        what: What::TestCase {
            test: 22,
            args: case_82,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[5]",
        what: What::TestCase {
            test: 22,
            args: case_83,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[6]",
        what: What::TestCase {
            test: 22,
            args: case_84,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[7]",
        what: What::TestCase {
            test: 22,
            args: case_85,
        },
    },
    Check {
        name: "chess.tests.rules.castling case[8]",
        what: What::TestCase {
            test: 22,
            args: case_86,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[0]",
        what: What::TestCase {
            test: 23,
            args: case_87,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[1]",
        what: What::TestCase {
            test: 23,
            args: case_88,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[2]",
        what: What::TestCase {
            test: 23,
            args: case_89,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[3]",
        what: What::TestCase {
            test: 23,
            args: case_90,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[4]",
        what: What::TestCase {
            test: 23,
            args: case_91,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[5]",
        what: What::TestCase {
            test: 23,
            args: case_92,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[6]",
        what: What::TestCase {
            test: 23,
            args: case_93,
        },
    },
    Check {
        name: "chess.tests.rules.leads_to case[7]",
        what: What::TestCase {
            test: 23,
            args: case_94,
        },
    },
    Check {
        name: "chess.tests.rules.in_passing case[0]",
        what: What::TestCase {
            test: 24,
            args: case_95,
        },
    },
    Check {
        name: "chess.tests.rules.in_passing case[1]",
        what: What::TestCase {
            test: 24,
            args: case_96,
        },
    },
    Check {
        name: "chess.tests.rules.in_passing case[2]",
        what: What::TestCase {
            test: 24,
            args: case_97,
        },
    },
    Check {
        name: "chess.tests.rules.in_passing case[3]",
        what: What::TestCase {
            test: 24,
            args: case_98,
        },
    },
    Check {
        name: "chess.tests.rules.in_passing case[4]",
        what: What::TestCase {
            test: 24,
            args: case_99,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[0]",
        what: What::TestCase {
            test: 25,
            args: case_100,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[1]",
        what: What::TestCase {
            test: 25,
            args: case_101,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[2]",
        what: What::TestCase {
            test: 25,
            args: case_102,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[3]",
        what: What::TestCase {
            test: 25,
            args: case_103,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[4]",
        what: What::TestCase {
            test: 25,
            args: case_104,
        },
    },
    Check {
        name: "chess.tests.rules.pins_and_checks case[5]",
        what: What::TestCase {
            test: 25,
            args: case_105,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[0]",
        what: What::TestCase {
            test: 26,
            args: case_106,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[1]",
        what: What::TestCase {
            test: 26,
            args: case_107,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[2]",
        what: What::TestCase {
            test: 26,
            args: case_108,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[3]",
        what: What::TestCase {
            test: 26,
            args: case_109,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[4]",
        what: What::TestCase {
            test: 26,
            args: case_110,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[5]",
        what: What::TestCase {
            test: 26,
            args: case_111,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[6]",
        what: What::TestCase {
            test: 26,
            args: case_112,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[7]",
        what: What::TestCase {
            test: 26,
            args: case_113,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[8]",
        what: What::TestCase {
            test: 26,
            args: case_114,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[9]",
        what: What::TestCase {
            test: 26,
            args: case_115,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[10]",
        what: What::TestCase {
            test: 26,
            args: case_116,
        },
    },
    Check {
        name: "chess.tests.rules.makes_sense case[11]",
        what: What::TestCase {
            test: 26,
            args: case_117,
        },
    },
    Check {
        name: "chess.tests.rules.same_position case[0]",
        what: What::TestCase {
            test: 27,
            args: case_118,
        },
    },
    Check {
        name: "chess.tests.rules.same_position case[1]",
        what: What::TestCase {
            test: 27,
            args: case_119,
        },
    },
    Check {
        name: "chess.tests.rules.same_position case[2]",
        what: What::TestCase {
            test: 27,
            args: case_120,
        },
    },
    Check {
        name: "chess.tests.rules.same_position case[3]",
        what: What::TestCase {
            test: 27,
            args: case_121,
        },
    },
    Check {
        name: "chess.tests.rules.same_position case[4]",
        what: What::TestCase {
            test: 27,
            args: case_122,
        },
    },
    Check {
        name: "chess.tests.rules.said case[0]",
        what: What::TestCase {
            test: 28,
            args: case_123,
        },
    },
    Check {
        name: "chess.tests.rules.said case[1]",
        what: What::TestCase {
            test: 28,
            args: case_124,
        },
    },
    Check {
        name: "chess.tests.rules.said case[2]",
        what: What::TestCase {
            test: 28,
            args: case_125,
        },
    },
    Check {
        name: "chess.tests.rules.said case[3]",
        what: What::TestCase {
            test: 28,
            args: case_126,
        },
    },
    Check {
        name: "chess.tests.rules.said case[4]",
        what: What::TestCase {
            test: 28,
            args: case_127,
        },
    },
    Check {
        name: "chess.tests.rules.said case[5]",
        what: What::TestCase {
            test: 28,
            args: case_128,
        },
    },
    Check {
        name: "chess.tests.rules.said case[6]",
        what: What::TestCase {
            test: 28,
            args: case_129,
        },
    },
    Check {
        name: "chess.tests.rules.said case[7]",
        what: What::TestCase {
            test: 28,
            args: case_130,
        },
    },
    Check {
        name: "chess.tests.rules.said case[8]",
        what: What::TestCase {
            test: 28,
            args: case_131,
        },
    },
    Check {
        name: "chess.tests.rules.said case[9]",
        what: What::TestCase {
            test: 28,
            args: case_132,
        },
    },
    Check {
        name: "chess.tests.rules.promotions case[0]",
        what: What::TestCase {
            test: 29,
            args: case_133,
        },
    },
    Check {
        name: "chess.tests.rules.promotions case[1]",
        what: What::TestCase {
            test: 29,
            args: case_134,
        },
    },
    Check {
        name: "chess.tests.rules.over case[0]",
        what: What::TestCase {
            test: 30,
            args: case_135,
        },
    },
    Check {
        name: "chess.tests.rules.over case[1]",
        what: What::TestCase {
            test: 30,
            args: case_136,
        },
    },
    Check {
        name: "chess.tests.rules.over case[2]",
        what: What::TestCase {
            test: 30,
            args: case_137,
        },
    },
    Check {
        name: "chess.tests.rules.over case[3]",
        what: What::TestCase {
            test: 30,
            args: case_138,
        },
    },
    Check {
        name: "chess.tests.rules.over case[4]",
        what: What::TestCase {
            test: 30,
            args: case_139,
        },
    },
    Check {
        name: "chess.tests.rules.over case[5]",
        what: What::TestCase {
            test: 30,
            args: case_140,
        },
    },
    Check {
        name: "chess.tests.rules.over case[6]",
        what: What::TestCase {
            test: 30,
            args: case_141,
        },
    },
    Check {
        name: "chess.tests.rules.over case[7]",
        what: What::TestCase {
            test: 30,
            args: case_142,
        },
    },
    Check {
        name: "chess.tests.rules.over case[8]",
        what: What::TestCase {
            test: 30,
            args: case_143,
        },
    },
    Check {
        name: "chess.tests.rules.over case[9]",
        what: What::TestCase {
            test: 30,
            args: case_144,
        },
    },
    Check {
        name: "chess.tests.rules.over case[10]",
        what: What::TestCase {
            test: 30,
            args: case_145,
        },
    },
    Check {
        name: "chess.tests.rules.over case[11]",
        what: What::TestCase {
            test: 30,
            args: case_146,
        },
    },
    Check {
        name: "chess.tests.rules.over case[12]",
        what: What::TestCase {
            test: 30,
            args: case_147,
        },
    },
    Check {
        name: "chess.tests.rules.over case[13]",
        what: What::TestCase {
            test: 30,
            args: case_148,
        },
    },
    Check {
        name: "chess.tests.table.a_board_is_drawn_with_white_below",
        what: What::Test(31),
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[0]",
        what: What::TestCase {
            test: 32,
            args: case_150,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[1]",
        what: What::TestCase {
            test: 32,
            args: case_151,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[2]",
        what: What::TestCase {
            test: 32,
            args: case_152,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[3]",
        what: What::TestCase {
            test: 32,
            args: case_153,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[4]",
        what: What::TestCase {
            test: 32,
            args: case_154,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[5]",
        what: What::TestCase {
            test: 32,
            args: case_155,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[6]",
        what: What::TestCase {
            test: 32,
            args: case_156,
        },
    },
    Check {
        name: "chess.tests.table.how_a_position_stands case[7]",
        what: What::TestCase {
            test: 32,
            args: case_157,
        },
    },
    Check {
        name: "chess.tests.table.how_a_game_ended case[0]",
        what: What::TestCase {
            test: 33,
            args: case_158,
        },
    },
    Check {
        name: "chess.tests.table.how_a_game_ended case[1]",
        what: What::TestCase {
            test: 33,
            args: case_159,
        },
    },
    Check {
        name: "chess.tests.table.how_a_game_ended case[2]",
        what: What::TestCase {
            test: 33,
            args: case_160,
        },
    },
    Check {
        name: "chess.tests.table.every_command_shows_the_board",
        what: What::Test(34),
    },
    Check {
        name: "chess.tests.table.no_game_begins_anywhere",
        what: What::Test(35),
    },
    Check {
        name: "chess.tests.table.a_game_is_written_down",
        what: What::Test(36),
    },
    Check {
        name: "chess.tests.table.the_moves_of_any_position",
        what: What::Test(37),
    },
    Check {
        name: "chess.tests.table.a_draw_is_claimed_at_the_table",
        what: What::Test(38),
    },
    Check {
        name: "chess.tests.table.the_machine_at_the_table",
        what: What::Test(39),
    },
    Check {
        name: "chess.tests.table.what_may_be_asked_of_any_position",
        what: What::Test(40),
    },
];
