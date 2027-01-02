//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Hidden, Note, NoteArg, NoteValue, Param, Read, Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};

fn call_set_up_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::chess::position::Position>(args, 0, "p")?;
    Ok(crate::chess::game::set_up(m, &a0)?.to_data())
}

fn call_play_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::chess::moves::Move>(args, 0, "move")?;
    Ok(crate::chess::game::play(m, &a0)?.to_data())
}

fn call_take_back_2(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::chess::game::take_back(m)?.to_data())
}

fn call_claim_draw_3(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<
        Opt<crate::chess::moves::Move>,
    >(args, 0, "before")?;
    Ok(crate::chess::game::claim_draw(m, a0)?.to_data())
}

fn call_answer_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<Int>(args, 0, "depth")?;
    Ok(crate::chess::opponent::answer(m, a0)?.to_data())
}

fn call_show_board_5(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::chess::table::show_board(m)?.to_data())
}

fn call_new_6(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<String>(args, 0, "from")?;
    Ok(crate::chess::table::new(m, a0)?.to_data())
}

fn call_show_7(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::chess::table::show(m)?.to_data())
}

fn call_moves_of_8(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<Opt<String>>(args, 0, "from")?;
    Ok(crate::chess::table::moves_of(m, a0)?.to_data())
}

fn call_play_9(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "move")?;
    Ok(crate::chess::table::play(m, &a0)?.to_data())
}

fn call_answer_10(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<Int>(args, 0, "depth")?;
    Ok(crate::chess::table::answer(m, a0)?.to_data())
}

fn call_back_11(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::chess::table::back(m)?.to_data())
}

fn call_claim_12(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg_or_default::<Opt<String>>(args, 0, "before")?;
    Ok(crate::chess::table::claim(m, a0)?.to_data())
}

fn call_score_13(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::chess::table::score(m)?.to_data())
}

fn call_count_14(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "depth")?;
    let a1 = rt::app::arg_or_default::<String>(args, 1, "from")?;
    Ok(crate::chess::table::count(m, a0, a1)?.to_data())
}

fn call_best_15(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "depth")?;
    let a1 = rt::app::arg_or_default::<String>(args, 1, "from")?;
    Ok(crate::chess::table::best(m, a0, a1)?.to_data())
}

impl AsData for crate::chess::board::Side {
    fn to_data(&self) -> Data {
        match self {
            crate::chess::board::Side::White => Data::Variant("White", Vec::new()),
            crate::chess::board::Side::Black => Data::Variant("Black", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "White" => Some(crate::chess::board::Side::White),
            "Black" => Some(crate::chess::board::Side::Black),
            _ => None,
        }
    }
}

impl AsData for crate::chess::board::Kind {
    fn to_data(&self) -> Data {
        match self {
            crate::chess::board::Kind::Pawn => Data::Variant("Pawn", Vec::new()),
            crate::chess::board::Kind::Knight => Data::Variant("Knight", Vec::new()),
            crate::chess::board::Kind::Bishop => Data::Variant("Bishop", Vec::new()),
            crate::chess::board::Kind::Rook => Data::Variant("Rook", Vec::new()),
            crate::chess::board::Kind::Queen => Data::Variant("Queen", Vec::new()),
            crate::chess::board::Kind::King => Data::Variant("King", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Pawn" => Some(crate::chess::board::Kind::Pawn),
            "Knight" => Some(crate::chess::board::Kind::Knight),
            "Bishop" => Some(crate::chess::board::Kind::Bishop),
            "Rook" => Some(crate::chess::board::Kind::Rook),
            "Queen" => Some(crate::chess::board::Kind::Queen),
            "King" => Some(crate::chess::board::Kind::King),
            _ => None,
        }
    }
}

impl AsData for crate::chess::board::Piece {
    fn to_data(&self) -> Data {
        Data::Record(vec![("side", self.side.to_data()), ("kind", self.kind.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::chess::board::Piece {
            side: AsData::from_data(d.field_at(0, "side")?)?,
            kind: AsData::from_data(d.field_at(1, "kind")?)?,
        })
    }
}

impl AsData for crate::chess::ending::Reason {
    fn to_data(&self) -> Data {
        match self {
            crate::chess::ending::Reason::Stalemate => {
                Data::Variant("Stalemate", Vec::new())
            }
            crate::chess::ending::Reason::DeadPosition => {
                Data::Variant("DeadPosition", Vec::new())
            }
            crate::chess::ending::Reason::Threefold => {
                Data::Variant("Threefold", Vec::new())
            }
            crate::chess::ending::Reason::FiftyMoves => {
                Data::Variant("FiftyMoves", Vec::new())
            }
            crate::chess::ending::Reason::Fivefold => {
                Data::Variant("Fivefold", Vec::new())
            }
            crate::chess::ending::Reason::SeventyFiveMoves => {
                Data::Variant("SeventyFiveMoves", Vec::new())
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Stalemate" => Some(crate::chess::ending::Reason::Stalemate),
            "DeadPosition" => Some(crate::chess::ending::Reason::DeadPosition),
            "Threefold" => Some(crate::chess::ending::Reason::Threefold),
            "FiftyMoves" => Some(crate::chess::ending::Reason::FiftyMoves),
            "Fivefold" => Some(crate::chess::ending::Reason::Fivefold),
            "SeventyFiveMoves" => Some(crate::chess::ending::Reason::SeventyFiveMoves),
            _ => None,
        }
    }
}

impl AsData for crate::chess::game::Ply {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("before", self.before.to_data()), ("move", self.r#move.to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::chess::game::Ply {
            before: AsData::from_data(d.field_at(0, "before")?)
                .filter(|v: &crate::chess::position::Position| {
                    crate::conform::lawful(v).unwrap_or(false)
                })?,
            r#move: AsData::from_data(d.field_at(1, "move")?)?,
        })
    }
}

impl AsData for crate::chess::moves::Move {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("from", Int::from(self.from).to_data()),
                ("to", Int::from(self.to).to_data()),
                ("promotion", self.promotion.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::chess::moves::Move {
            from: AsData::from_data(d.field_at(0, "from")?)
                .filter(|v: &Int| crate::conform::square(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            to: AsData::from_data(d.field_at(1, "to")?)
                .filter(|v: &Int| crate::conform::square(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            promotion: AsData::from_data(d.field_at(2, "promotion")?)
                .filter(|v: &Opt<crate::chess::board::Kind>| {
                    crate::conform::option_officer(v).unwrap_or(false)
                })?,
        })
    }
}

impl AsData for crate::chess::position::Right {
    fn to_data(&self) -> Data {
        match self {
            crate::chess::position::Right::WhiteShort => {
                Data::Variant("WhiteShort", Vec::new())
            }
            crate::chess::position::Right::WhiteLong => {
                Data::Variant("WhiteLong", Vec::new())
            }
            crate::chess::position::Right::BlackShort => {
                Data::Variant("BlackShort", Vec::new())
            }
            crate::chess::position::Right::BlackLong => {
                Data::Variant("BlackLong", Vec::new())
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "WhiteShort" => Some(crate::chess::position::Right::WhiteShort),
            "WhiteLong" => Some(crate::chess::position::Right::WhiteLong),
            "BlackShort" => Some(crate::chess::position::Right::BlackShort),
            "BlackLong" => Some(crate::chess::position::Right::BlackLong),
            _ => None,
        }
    }
}

impl AsData for crate::chess::position::Position {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("board", self.board.to_data()),
                ("turn", self.turn.to_data()),
                ("rights", self.rights.to_data()),
                ("passed", self.passed.to_data()),
                ("quiet", self.quiet.to_data()),
                ("round", self.round.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::chess::position::Position {
            board: AsData::from_data(d.field_at(0, "board")?)
                .filter(|v: &BTreeMap<Int, crate::chess::board::Piece>| {
                    crate::conform::board(v).unwrap_or(false)
                })?,
            turn: AsData::from_data(d.field_at(1, "turn")?)?,
            rights: AsData::from_data(d.field_at(2, "rights")?)?,
            passed: AsData::from_data(d.field_at(3, "passed")?)
                .filter(|v: &Opt<Int>| {
                    crate::conform::option_square(v).unwrap_or(false)
                })?,
            quiet: AsData::from_data(d.field_at(4, "quiet")?)
                .filter(|v: &Int| crate::conform::int_where2(v).unwrap_or(false))?,
            round: AsData::from_data(d.field_at(5, "round")?)
                .filter(|v: &Int| crate::conform::int_where3(v).unwrap_or(false))?,
        })
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(
        vec![
            ("current", w.current.to_data()),
            ("past", w.past.to_data()),
            ("claimed", w.claimed.to_data()),
        ],
    )
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(_w: World, d: &Data) -> Option<World> {
    Some(World {
        current: AsData::from_data(d.field("current")?)?,
        past: AsData::from_data(d.field("past")?)?,
        claimed: AsData::from_data(d.field("claimed")?)?,
    })
}

/// The app `apps.rust.ChessRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "ChessRust",
    executable: "chess",
    variables: "CHESS",
    qualified: "apps.rust.ChessRust",
    module: "apps.rust",
    target: Some("rust"),
    shape: None,
    notes: &[
        Note {
            library: "cli",
            name: "bin",
            args: &[
                NoteArg {
                    param: "name",
                    value: NoteValue::Text("chess"),
                },
            ],
        },
        Note {
            library: "cli",
            name: "store",
            args: &[
                NoteArg {
                    param: "at",
                    value: NoteValue::Variant(
                        "file",
                        &[
                            NoteArg {
                                param: "path",
                                value: NoteValue::Text(".chess.json"),
                            },
                        ],
                    ),
                },
            ],
        },
    ],
    params: &[
        AppParam {
            name: "rules",
            decls: &[
                Decl::Rule(6),
                Decl::Rule(7),
                Decl::Rule(8),
                Decl::Rule(9),
                Decl::Rule(10),
                Decl::Rule(11),
                Decl::Rule(12),
                Decl::Rule(13),
                Decl::Rule(14),
                Decl::Rule(15),
            ],
        },
    ],
    rules: &[
        Rule {
            name: "set_up",
            qualified: "chess.game.set_up",
            why: Some("a game may start anywhere the rules make sense"),
            params: &[
                Param {
                    name: "p",
                    ty: &TY_LAWFUL,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["current.write", "past.write", "claimed.write"],
            writes: true,
            call: call_set_up_0,
        },
        Rule {
            name: "play",
            qualified: "chess.game.play",
            why: Some("one move by the side to move; the other side is next"),
            params: &[
                Param {
                    name: "move",
                    ty: &TY_MOVE,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["claimed.read", "current.write", "past.write"],
            writes: true,
            call: call_play_1,
        },
        Rule {
            name: "take_back",
            qualified: "chess.game.take_back",
            why: Some(
                "the last move never happened; what it ended is open again, a claimed draw too",
            ),
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["current.write", "past.write", "claimed.write"],
            writes: true,
            call: call_take_back_2,
        },
        Rule {
            name: "claim_draw",
            qualified: "chess.game.claim_draw",
            why: Some(
                "9.2.1 and 9.3: a third repetition or fifty quiet moves end nothing by themselves, the player to move must say so: of the position on the board, or of the one a move would lead to, which then is not played",
            ),
            params: &[
                Param {
                    name: "before",
                    ty: &TY_OPTION_MOVE,
                    has_default: true,
                },
            ],
            result: &TY_CLAIM,
            triggers: &[],
            uses: &["current.read", "past.read", "claimed.write"],
            writes: true,
            call: call_claim_draw_3,
        },
        Rule {
            name: "answer",
            qualified: "chess.opponent.answer",
            why: Some("the machine's move, under the same rule as everybody's"),
            params: &[
                Param {
                    name: "depth",
                    ty: &TY_DEPTH,
                    has_default: true,
                },
            ],
            result: &TY_MOVE,
            triggers: &[],
            uses: &["game.claimed.read", "game.current.write", "game.past.write"],
            writes: true,
            call: call_answer_4,
        },
        Rule {
            name: "show_board",
            qualified: "chess.table.show_board",
            why: None,
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "game.current.read",
                "game.past.read",
                "game.claimed.read",
                "out.write",
            ],
            writes: false,
            call: call_show_board_5,
        },
        Rule {
            name: "new",
            qualified: "chess.table.new",
            why: Some(
                "a new game, from the opening or from a position in Forsyth-Edwards Notation",
            ),
            params: &[
                Param {
                    name: "from",
                    ty: &TY_TEXT,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("new"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.write",
                "game.past.write",
                "game.claimed.write",
                "out.write",
            ],
            writes: true,
            call: call_new_6,
        },
        Rule {
            name: "show",
            qualified: "chess.table.show",
            why: Some(
                "the board, whose turn it is, and the position as text to take elsewhere",
            ),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("show"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.read",
                "game.past.read",
                "game.claimed.read",
                "out.write",
            ],
            writes: false,
            call: call_show_7,
        },
        Rule {
            name: "moves_of",
            qualified: "chess.table.moves_of",
            why: Some(
                "how a game stands and what may be played, each move both ways it can be written; of the game here, or of any position",
            ),
            params: &[
                Param {
                    name: "from",
                    ty: &TY_OPTION_TEXT,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("moves"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.read",
                "game.past.read",
                "game.claimed.read",
                "out.write",
            ],
            writes: false,
            call: call_moves_of_8,
        },
        Rule {
            name: "play",
            qualified: "chess.table.play",
            why: Some(
                "a move by its squares, e2e4 and e7e8q, or as players write it, Nf3 and e8=Q",
            ),
            params: &[
                Param {
                    name: "move",
                    ty: &TY_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("play"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.write",
                "game.past.write",
                "game.claimed.read",
                "out.write",
            ],
            writes: true,
            call: call_play_9,
        },
        Rule {
            name: "answer",
            qualified: "chess.table.answer",
            why: Some("the machine moves for the side to move"),
            params: &[
                Param {
                    name: "depth",
                    ty: &TY_DEPTH,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("answer"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.write",
                "game.past.write",
                "game.claimed.read",
                "out.write",
            ],
            writes: true,
            call: call_answer_10,
        },
        Rule {
            name: "back",
            qualified: "chess.table.back",
            why: Some("the last move is taken back"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("back"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.write",
                "game.past.write",
                "game.claimed.write",
                "out.write",
            ],
            writes: true,
            call: call_back_11,
        },
        Rule {
            name: "claim",
            qualified: "chess.table.claim",
            why: Some(
                "the player to move claims a draw, for the board as it is or as a move would make it",
            ),
            params: &[
                Param {
                    name: "before",
                    ty: &TY_OPTION_TEXT,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("claim"),
                        },
                    ],
                },
            ],
            uses: &[
                "game.current.read",
                "game.past.read",
                "game.claimed.write",
                "out.write",
            ],
            writes: true,
            call: call_claim_12,
        },
        Rule {
            name: "score",
            qualified: "chess.table.score",
            why: Some("the game so far as players write it down"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("score"),
                        },
                    ],
                },
            ],
            uses: &["game.past.read", "out.write"],
            writes: false,
            call: call_score_13,
        },
        Rule {
            name: "count",
            qualified: "chess.table.count",
            why: Some(
                "how many ways there are to make so many moves: a number the world agrees on, so any backend can be asked for it",
            ),
            params: &[
                Param {
                    name: "depth",
                    ty: &TY_RANGE_0_9,
                    has_default: false,
                },
                Param {
                    name: "from",
                    ty: &TY_TEXT,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("count"),
                        },
                    ],
                },
            ],
            uses: &["out.write"],
            writes: false,
            call: call_count_14,
        },
        Rule {
            name: "best",
            qualified: "chess.table.best",
            why: Some(
                "what the machine would play, and what it thinks that is worth to the side to move",
            ),
            params: &[
                Param {
                    name: "depth",
                    ty: &TY_DEPTH,
                    has_default: false,
                },
                Param {
                    name: "from",
                    ty: &TY_TEXT,
                    has_default: true,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("best"),
                        },
                    ],
                },
            ],
            uses: &["out.write"],
            writes: false,
            call: call_best_15,
        },
    ],
    fns: &[],
    externs: &[],
    states: &[
        State {
            key: "current",
            qualified: "chess.game.current",
            ty: &TY_LAWFUL,
        },
        State {
            key: "past",
            qualified: "chess.game.past",
            ty: &TY_LIST_PLY,
        },
        State {
            key: "claimed",
            qualified: "chess.game.claimed",
            ty: &TY_OPTION_CLAIM,
        },
    ],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[
        ("chess.table.new", &[("from", "Text")]),
        ("chess.table.moves_of", &[("from", "Text")]),
        ("chess.table.play", &[("move", "Text")]),
        ("chess.table.answer", &[("depth", "Depth: 1 to 6")]),
        ("chess.table.claim", &[("before", "Text")]),
        ("chess.table.count", &[("depth", "Int: 0 to 9"), ("from", "Text")]),
        ("chess.table.best", &[("depth", "Depth: 1 to 6"), ("from", "Text")]),
    ],
    reads: &[
        Read {
            library: "cli",
            handler: "out",
            op: "text",
            read: |m| Ok(crate::machine::out_text(m)?.to_data()),
        },
    ],
    sentence: |_| None,
    answers: None,
    world_data,
    data_world,
};

/// `Lawful`.
pub static TY_LAWFUL: Ty = Ty {
    name: "Lawful",
    wanted: "Position where lawful(self)",
    shape: Shape::Record(
        &[
            ("board", &TY_BOARD),
            ("turn", &TY_SIDE),
            ("rights", &TY_SET_RIGHT),
            ("passed", &TY_OPTION_SQUARE),
            ("quiet", &TY_INT_WHERE2),
            ("round", &TY_INT_WHERE3),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<
        crate::chess::position::Position,
    >(d, |v| crate::conform::lawful(v).unwrap_or(false)),
};

/// `Board`.
pub static TY_BOARD: Ty = Ty {
    name: "Board",
    wanted: "Map[0..=63, Piece]",
    shape: Shape::Map(&TY_SQUARE, &TY_PIECE),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Int, crate::chess::board::Piece>,
    >(d, |v| crate::conform::board(v).unwrap_or(false)),
};

/// `Square`.
pub static TY_SQUARE: Ty = Ty {
    name: "Square",
    wanted: "0..=63",
    shape: Shape::Int,
    range: Some((0, 63)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::square(v).unwrap_or(false)),
};

/// `Piece`.
pub static TY_PIECE: Ty = Ty {
    name: "Piece",
    wanted: "Piece",
    shape: Shape::Record(&[("side", &TY_SIDE), ("kind", &TY_KIND)]),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::board::Piece>(d, |_| true),
};

/// `Side`.
pub static TY_SIDE: Ty = Ty {
    name: "Side",
    wanted: "White | Black",
    shape: Shape::Sum(&[("White", &[]), ("Black", &[])]),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::board::Side>(d, |_| true),
};

/// `Kind`.
pub static TY_KIND: Ty = Ty {
    name: "Kind",
    wanted: "Pawn | Knight | Bishop | Rook | Queen | King",
    shape: Shape::Sum(
        &[
            ("Pawn", &[]),
            ("Knight", &[]),
            ("Bishop", &[]),
            ("Rook", &[]),
            ("Queen", &[]),
            ("King", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::board::Kind>(d, |_| true),
};

/// `Set[Right]`.
pub static TY_SET_RIGHT: Ty = Ty {
    name: "Set[Right]",
    wanted: "Set[WhiteShort | WhiteLong | BlackShort | BlackLong]",
    shape: Shape::Set(&TY_RIGHT),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<crate::chess::position::Right>>(d, |_| true),
};

/// `Right`.
pub static TY_RIGHT: Ty = Ty {
    name: "Right",
    wanted: "WhiteShort | WhiteLong | BlackShort | BlackLong",
    shape: Shape::Sum(
        &[
            ("WhiteShort", &[]),
            ("WhiteLong", &[]),
            ("BlackShort", &[]),
            ("BlackLong", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::position::Right>(d, |_| true),
};

/// `Option[Square]`.
pub static TY_OPTION_SQUARE: Ty = Ty {
    name: "Option[Square]",
    wanted: "Option[0..=63]",
    shape: Shape::Option(&TY_SQUARE),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<Int>,
    >(d, |v| crate::conform::option_square(v).unwrap_or(false)),
};

/// `Int where self >= 0`.
pub static TY_INT_WHERE2: Ty = Ty {
    name: "Int where self >= 0",
    wanted: "Int where self >= 0",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::int_where2(v).unwrap_or(false)),
};

/// `Int where self >= 1`.
pub static TY_INT_WHERE3: Ty = Ty {
    name: "Int where self >= 1",
    wanted: "Int where self >= 1",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::int_where3(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `Move`.
pub static TY_MOVE: Ty = Ty {
    name: "Move",
    wanted: "Move",
    shape: Shape::Record(
        &[("from", &TY_SQUARE), ("to", &TY_SQUARE), ("promotion", &TY_OPTION_OFFICER)],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::moves::Move>(d, |_| true),
};

/// `Option[Officer]`.
pub static TY_OPTION_OFFICER: Ty = Ty {
    name: "Option[Officer]",
    wanted: "Option[Pawn | Knight | Bishop | Rook | Queen | King where self != Pawn and self != King]",
    shape: Shape::Option(&TY_OFFICER),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<crate::chess::board::Kind>,
    >(d, |v| crate::conform::option_officer(v).unwrap_or(false)),
};

/// `Officer`.
pub static TY_OFFICER: Ty = Ty {
    name: "Officer",
    wanted: "Pawn | Knight | Bishop | Rook | Queen | King where self != Pawn and self != King",
    shape: Shape::Sum(
        &[
            ("Pawn", &[]),
            ("Knight", &[]),
            ("Bishop", &[]),
            ("Rook", &[]),
            ("Queen", &[]),
            ("King", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<
        crate::chess::board::Kind,
    >(d, |v| crate::conform::officer(v).unwrap_or(false)),
};

/// `Option[Move]`.
pub static TY_OPTION_MOVE: Ty = Ty {
    name: "Option[Move]",
    wanted: "Option[Move]",
    shape: Shape::Option(&TY_MOVE),
    range: None,
    admits: |d| rt::data::admits::<Opt<crate::chess::moves::Move>>(d, |_| true),
};

/// `Claim`.
pub static TY_CLAIM: Ty = Ty {
    name: "Claim",
    wanted: "Stalemate | DeadPosition | Threefold | FiftyMoves | Fivefold | SeventyFiveMoves where self in [Threefold, FiftyMoves]",
    shape: Shape::Sum(
        &[
            ("Stalemate", &[]),
            ("DeadPosition", &[]),
            ("Threefold", &[]),
            ("FiftyMoves", &[]),
            ("Fivefold", &[]),
            ("SeventyFiveMoves", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<
        crate::chess::ending::Reason,
    >(d, |v| crate::conform::claim(v).unwrap_or(false)),
};

/// `Depth`.
pub static TY_DEPTH: Ty = Ty {
    name: "Depth",
    wanted: "1..=6",
    shape: Shape::Int,
    range: Some((1, 6)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::depth(v).unwrap_or(false)),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `Option[Text]`.
pub static TY_OPTION_TEXT: Ty = Ty {
    name: "Option[Text]",
    wanted: "Option[Text]",
    shape: Shape::Option(&TY_TEXT),
    range: None,
    admits: |d| rt::data::admits::<Opt<String>>(d, |_| true),
};

/// `0..=9`.
pub static TY_RANGE_0_9: Ty = Ty {
    name: "0..=9",
    wanted: "0..=9",
    shape: Shape::Int,
    range: Some((0, 9)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_9(v).unwrap_or(false)),
};

/// `List[Ply]`.
pub static TY_LIST_PLY: Ty = Ty {
    name: "List[Ply]",
    wanted: "List[Ply]",
    shape: Shape::List(&TY_PLY),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::chess::game::Ply>>(d, |_| true),
};

/// `Ply`.
pub static TY_PLY: Ty = Ty {
    name: "Ply",
    wanted: "Ply",
    shape: Shape::Record(&[("before", &TY_LAWFUL), ("move", &TY_MOVE)]),
    range: None,
    admits: |d| rt::data::admits::<crate::chess::game::Ply>(d, |_| true),
};

/// `Option[Claim]`.
pub static TY_OPTION_CLAIM: Ty = Ty {
    name: "Option[Claim]",
    wanted: "Option[Stalemate | DeadPosition | Threefold | FiftyMoves | Fivefold | SeventyFiveMoves where self in [Threefold, FiftyMoves]]",
    shape: Shape::Option(&TY_CLAIM),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<crate::chess::ending::Reason>,
    >(d, |v| crate::conform::option_claim(v).unwrap_or(false)),
};
