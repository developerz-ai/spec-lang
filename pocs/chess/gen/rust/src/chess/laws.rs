//! Module `chess.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use std::collections::BTreeMap;

/// Fn `chess.laws.men`, `chess/laws.slg:90`.
pub fn men(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    side: &crate::chess::board::Side,
) -> R<Int> {
    Ok(
        rt::int::count(
            rt::list::those(
                    &b.values().cloned().collect::<Vec<_>>(),
                    |it: &crate::chess::board::Piece| -> R<bool> { Ok(it.side == *side) },
                )?
                .len(),
        ),
    )
}

/// what a quiet move leaves as it was: how many men there are, and where the pawns stand
///
/// Fn `chess.laws.still`, `chess/laws.slg:92`.
pub fn still(b: &BTreeMap<Int, crate::chess::board::Piece>) -> R<(Int, Vec<Int>)> {
    let result: (Int, Vec<Int>) = (
        rt::int::count(b.len()),
        rt::list::filter(
            &b.keys().cloned().collect::<Vec<_>>(),
            |&it: &Int| -> R<bool> {
                Ok(rt::list::map_at(b, &it)?.kind == crate::chess::board::Kind::Pawn)
            },
        )?,
    );
    rt::claim(
        crate::conform::tuple_int_list_square(&result)?,
        "the result of chess.laws.still",
    )?;
    Ok(result)
}

/// Test `chess.laws.a_walk_begins_where_it_says`, `chess/laws.slg:34`.
pub fn a_walk_begins_where_it_says(m: &mut Machine) -> R<()> {
    crate::chess::tests::walk::begin(m, 3)?;
    rt::assert(
        m.world.current == *rt::list::at(crate::chess::tests::walk::near()?, 3)?,
    )?;
    crate::chess::tests::walk::step(m, 0)?;
    rt::assert(
        rt::list::map(
            &m.world.past,
            |it: &crate::chess::game::Ply| -> R<crate::chess::position::Position> {
                Ok(it.before.clone())
            },
        )? == vec![rt::list::at(crate::chess::tests::walk::near()?, 3)?.to_owned()],
    )?;
    Ok(())
}

/// Test `chess.laws.a_move_and_its_taking_back_is_nothing`, `chess/laws.slg:41`.
pub fn a_move_and_its_taking_back_is_nothing(
    m: &mut Machine,
    n: Int,
    pick: Int,
) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.a_move_and_its_taking_back_is_nothing",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.a_move_and_its_taking_back_is_nothing",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = rt::list::at(
            crate::chess::tests::walk::near()?,
            n,
        )?
        .to_owned();
    crate::chess::game::set_up(m, &p)?;
    let may: Vec<crate::chess::moves::Move> = crate::chess::game::choices(m)?;
    if rt::int::count(may.len()) > 0 {
        crate::chess::game::play(
            m,
            rt::list::at(&may, rt::int::modulo(pick, rt::int::count(may.len()))?)?,
        )?;
        crate::chess::game::take_back(m)?;
    }
    rt::assert(m.world.current == p && rt::int::count(m.world.past.len()) == 0)?;
    Ok(())
}

/// a list that is short of a move breaks no other law: this one holds the quick way to the legal moves against the rule itself, and asks the rule about moves that are none: any two squares, and what the other side could do
///
/// Test `chess.laws.no_legal_move_is_left_out`, `chess/laws.slg:52`.
pub fn no_legal_move_is_left_out(
    _m: &mut Machine,
    n: Int,
    pick: Int,
    any: crate::chess::moves::Move,
) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.no_legal_move_is_left_out",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.no_legal_move_is_left_out",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    rt::digest::value("any", &any);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    let may: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(&p)?;
    rt::assert(
        may
            == rt::list::filter(
                &crate::chess::moves::tries(&p)?,
                |it: &crate::chess::moves::Move| -> R<bool> {
                    crate::chess::moves::allowed(&p, it)
                },
            )?,
    )?;
    rt::assert(crate::chess::moves::stuck(&p)? == (rt::int::count(may.len()) == 0))?;
    rt::assert(crate::chess::moves::allowed(&p, &any)? == may.contains(&any))?;
    let mut tmp1 = p.clone();
    let tmp2 = crate::chess::board::other(&p.turn)?;
    tmp1.turn = tmp2;
    let tmp3 = Opt::None;
    rt::claim(crate::conform::option_square(&tmp3)?, "field `passed`")?;
    tmp1.passed = tmp3;
    let turned: crate::chess::position::Position = tmp1;
    rt::assert(
        !rt::list::any(
            &crate::chess::moves::tries(&turned)?,
            |it: &crate::chess::moves::Move| -> R<bool> {
                crate::chess::moves::allowed(&p, it)
            },
        )?,
    )?;
    Ok(())
}

/// a pawn that goes two squares goes over nobody, nor does a king that castles, nor its rook; and through check is where the king alone could not have gone
///
/// Test `chess.laws.only_knights_jump`, `chess/laws.slg:63`.
pub fn only_knights_jump(_m: &mut Machine, n: Int, pick: Int) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.only_knights_jump",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.only_knights_jump",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    let may: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(&p)?;
    for m_ in rt::list::filter(
        &may,
        |it: &crate::chess::moves::Move| -> R<bool> {
            Ok(
                rt::list::map_at(&p.board, &Int::from(it.from))?.kind
                    != crate::chess::board::Kind::Knight,
            )
        },
    )? {
        rt::assert(
            crate::chess::tests::reach::clear(
                &p.board,
                Int::from(m_.from),
                Int::from(m_.to),
            )?,
        )?;
        if rt::list::map_at(&p.board, &Int::from(m_.from))?.kind
            == crate::chess::board::Kind::King
            && rt::int::abs(Int::from(m_.to) - Int::from(m_.from))? == 2
        {
            rt::assert(
                crate::chess::tests::reach::clear(
                    &p.board,
                    Int::from(m_.from),
                    if m_.to > m_.from {
                        Int::from(m_.from) + 3
                    } else {
                        Int::from(m_.from) - 4
                    },
                )?,
            )?;
            rt::assert(!crate::chess::position::in_check(&p.board, &p.turn)?)?;
            rt::assert(
                may
                    .contains(
                        &crate::chess::moves::Move::new(
                            Int::from(m_.from),
                            rt::int::shr(Int::from(m_.from) + Int::from(m_.to), 1)?,
                            None,
                        )?,
                    ),
            )?;
        }
    }
    Ok(())
}

/// where men go and what they attack are worked out apart; on a square with an enemy they must agree
///
/// Test `chess.laws.a_man_takes_what_it_attacks`, `chess/laws.slg:81`.
pub fn a_man_takes_what_it_attacks(_m: &mut Machine, n: Int, pick: Int) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.a_man_takes_what_it_attacks",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.a_man_takes_what_it_attacks",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    let goes: Vec<Int> = rt::list::map(
        &crate::chess::moves::tries(&p)?,
        |it: &crate::chess::moves::Move| -> R<Int> { Ok(Int::from(it.to)) },
    )?;
    for s in rt::list::filter(
        &p.board.keys().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> { Ok(rt::list::map_at(&p.board, &it)?.side != p.turn) },
    )? {
        rt::assert(
            crate::chess::board::attacked(&p.board, s, &p.turn)? == goes.contains(&s),
        )?;
    }
    Ok(())
}

/// what is left is a position again, so no king can be taken: pins, checks from behind, a king that steps back on the line of its check, a pawn taken in passing that uncovers a rook. A move that takes takes one man of the other side, any other move none, and nobody comes to the board. The fifty moves are counted from the last pawn move or capture, and a king or rook that comes home again has still moved
///
/// Test `chess.laws.what_a_move_leaves_behind`, `chess/laws.slg:95`.
pub fn what_a_move_leaves_behind(_m: &mut Machine, n: Int, pick: Int) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.what_a_move_leaves_behind",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.what_a_move_leaves_behind",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    for m_ in crate::chess::moves::legal(&p)? {
        let next: crate::chess::position::Position = crate::chess::moves::after(
            &p,
            &m_,
        )?;
        let takes: bool = p.board.contains_key(&Int::from(m_.to))
            || crate::chess::moves::in_passing(&p, &m_)?;
        rt::assert(crate::chess::position::lawful(&next)?)?;
        rt::assert(men(&next.board, &p.turn)? == men(&p.board, &p.turn)?)?;
        rt::assert(
            (rt::int::count(p.board.len()) - rt::int::count(next.board.len()))
                == (if takes { 1 } else { 0 }),
        )?;
        rt::assert(
            next.quiet
                == (if still(&next.board)? == still(&p.board)? {
                    rt::int::add(p.quiet, 1)?
                } else {
                    0
                }),
        )?;
        rt::assert(
            rt::list::all(
                &next.rights.iter().cloned().collect::<Vec<_>>(),
                |it: &crate::chess::position::Right| -> R<bool> {
                    Ok(p.rights.contains(it))
                },
            )?,
        )?;
    }
    Ok(())
}

/// a position is its text. A move as it is said names one move: file, rank or both are there when they have to be; only moves to one square can be said alike
///
/// Test `chess.laws.texts_say_one_thing`, `chess/laws.slg:109`.
pub fn texts_say_one_thing(_m: &mut Machine, n: Int, pick: Int) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.texts_say_one_thing",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.texts_say_one_thing",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    let may: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(&p)?;
    rt::assert(crate::chess::fen::read(&crate::chess::fen::write(&p)?)? == p)?;
    for rivals in rt::list::filter(
        &rt::list::group_by(
                &may,
                |it: &crate::chess::moves::Move| -> R<Int> { Ok(Int::from(it.to)) },
            )?
            .values()
            .cloned()
            .collect::<Vec<_>>(),
        |it: &Vec<crate::chess::moves::Move>| -> R<bool> {
            Ok(rt::int::count(it.len()) > 1)
        },
    )? {
        let said: Vec<String> = rt::list::map(
            &rivals,
            |it: &crate::chess::moves::Move| -> R<String> {
                crate::chess::notation::said(&p, &may, it)
            },
        )?;
        rt::assert(rt::list::distinct(&said) == said)?;
    }
    Ok(())
}

/// a rule that is right for white and wrong for black shows here
///
/// Test `chess.laws.colours_do_not_matter`, `chess/laws.slg:120`.
pub fn colours_do_not_matter(_m: &mut Machine, n: Int, pick: Int) -> R<()> {
    rt::claim(
        crate::conform::near(&n)?,
        "argument `n` of chess.laws.colours_do_not_matter",
    )?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.laws.colours_do_not_matter",
    )?;
    rt::digest::value("n", &n);
    rt::digest::value("pick", &pick);
    let p: crate::chess::position::Position = crate::chess::tests::walk::wander(
        n,
        pick,
    )?;
    let turned: crate::chess::position::Position = crate::chess::tests::mirror::position(
        &p,
    )?;
    rt::assert(
        rt::list::sort(&crate::chess::moves::legal(&turned)?, false)
            == rt::list::sort(
                &rt::list::map(
                    &crate::chess::moves::legal(&p)?,
                    |it: &crate::chess::moves::Move| -> R<crate::chess::moves::Move> {
                        crate::chess::tests::mirror::r#move(it)
                    },
                )?,
                false,
            ),
    )?;
    rt::assert(
        crate::chess::search::weigh(&turned)? == crate::chess::search::weigh(&p)?,
    )?;
    Ok(())
}

/// that no move leaves its own side in check is the type of `current` already: in a `Lawful` position the side that is not to move is not in check
///
/// Law `chess.laws.an_ended_game_takes_no_move`, `chess/laws.slg:25`.
pub fn an_ended_game_takes_no_move(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                (!((matches!(&s.event, crate::machine::Event::Step { .. }))
                    && (s.reply.is_ok())))
                    || (crate::chess::ending::judge(
                        &rt::list::concat(
                            &rt::list::map(
                                &s.before.past,
                                |
                                    it: &crate::chess::game::Ply,
                                | -> R<crate::chess::position::Position> {
                                    Ok(it.before.clone())
                                },
                            )?,
                            std::slice::from_ref(&s.before.current),
                        ),
                    )? == crate::chess::ending::Verdict::Open),
            )
        },
    )
}

/// a walk is one move from one position, or the laws that walk would play whole games, a hundred times over
///
/// Law `chess.laws.a_walk_ends_with_its_move`, `chess/laws.slg:30`.
pub fn a_walk_ends_with_its_move(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                rt::int::count(s.before.past.len()) <= 0
                    || (matches!(&s.reply, Err(tmp1) if tmp1.name == "FarEnough")),
            )
        },
    )
}
