//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Hidden, Note, NoteArg, NoteValue, Param, Read, Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};

fn call_done_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::raft::server::Turn>(args, 0, "turn")?;
    Ok(crate::raft::node::done(m, &a0)?.to_data())
}

fn call_start_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "no")?;
    Ok(crate::raft::node::start(m, a0)?.to_data())
}

fn call_time_out_2(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::raft::node::time_out(m)?.to_data())
}

fn call_beat_3(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::raft::node::beat(m)?.to_data())
}

fn call_hear_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "line")?;
    Ok(crate::raft::node::hear(m, &a0)?.to_data())
}

fn call_ask_5(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "value")?;
    Ok(crate::raft::node::ask(m, a0)?.to_data())
}

fn call_change_6(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "who")?;
    Ok(crate::raft::node::change(m, a0)?.to_data())
}

fn call_show_7(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::raft::node::show(m)?.to_data())
}

impl AsData for crate::raft::model::What {
    fn to_data(&self) -> Data {
        match self {
            crate::raft::model::What::Put { value } => {
                Data::Variant("Put", vec![("value", value.to_data())])
            }
            crate::raft::model::What::Cluster { of } => {
                Data::Variant("Cluster", vec![("of", of.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Put" => {
                Some(crate::raft::model::What::Put {
                    value: AsData::from_data(d.field_at(0, "value")?)
                        .filter(|v: &Int| crate::conform::value(v).unwrap_or(false))?,
                })
            }
            "Cluster" => {
                Some(crate::raft::model::What::Cluster {
                    of: AsData::from_data(d.field_at(0, "of")?)
                        .filter(|v: &BTreeSet<Int>| {
                            crate::conform::members(v).unwrap_or(false)
                        })?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::raft::model::Entry {
    fn to_data(&self) -> Data {
        Data::Record(vec![("term", self.term.to_data()), ("what", self.what.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::model::Entry {
            term: AsData::from_data(d.field_at(0, "term")?)
                .filter(|v: &Int| crate::conform::term(v).unwrap_or(false))?,
            what: AsData::from_data(d.field_at(1, "what")?)?,
        })
    }
}

impl AsData for crate::raft::model::Place {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("term", self.term.to_data()), ("index", self.index.to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::model::Place {
            term: AsData::from_data(d.field_at(0, "term")?)
                .filter(|v: &Int| crate::conform::term(v).unwrap_or(false))?,
            index: AsData::from_data(d.field_at(1, "index")?)
                .filter(|v: &Int| crate::conform::index(v).unwrap_or(false))?,
        })
    }
}

impl AsData for crate::raft::model::Kept {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("term", self.term.to_data()),
                ("vote", self.vote.to_data()),
                ("log", self.log.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::model::Kept {
            term: AsData::from_data(d.field_at(0, "term")?)
                .filter(|v: &Int| crate::conform::term(v).unwrap_or(false))?,
            vote: AsData::from_data(d.field_at(1, "vote")?)
                .filter(|v: &Opt<Int>| {
                    crate::conform::option_server_no(v).unwrap_or(false)
                })?,
            log: AsData::from_data(d.field_at(2, "log")?)?,
        })
    }
}

impl AsData for crate::raft::model::Role {
    fn to_data(&self) -> Data {
        match self {
            crate::raft::model::Role::Follower => Data::Variant("Follower", Vec::new()),
            crate::raft::model::Role::Candidate { votes } => {
                Data::Variant("Candidate", vec![("votes", votes.to_data())])
            }
            crate::raft::model::Role::Leader { next, held } => {
                Data::Variant(
                    "Leader",
                    vec![("next", next.to_data()), ("held", held.to_data())],
                )
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Follower" => Some(crate::raft::model::Role::Follower),
            "Candidate" => {
                Some(crate::raft::model::Role::Candidate {
                    votes: AsData::from_data(d.field_at(0, "votes")?)
                        .filter(|v: &BTreeSet<Int>| {
                            crate::conform::set_server_no(v).unwrap_or(false)
                        })?,
                })
            }
            "Leader" => {
                Some(crate::raft::model::Role::Leader {
                    next: AsData::from_data(d.field_at(0, "next")?)
                        .filter(|v: &BTreeMap<Int, Int>| {
                            crate::conform::map_server_no_index(v).unwrap_or(false)
                        })?,
                    held: AsData::from_data(d.field_at(1, "held")?)
                        .filter(|v: &BTreeMap<Int, Int>| {
                            crate::conform::map_server_no_index(v).unwrap_or(false)
                        })?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::raft::model::Server {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("kept", self.kept.to_data()),
                ("role", self.role.to_data()),
                ("commit", self.commit.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::model::Server {
            kept: AsData::from_data(d.field_at(0, "kept")?)?,
            role: AsData::from_data(d.field_at(1, "role")?)?,
            commit: AsData::from_data(d.field_at(2, "commit")?)
                .filter(|v: &Int| crate::conform::index(v).unwrap_or(false))?,
        })
    }
}

impl AsData for crate::raft::model::Says {
    fn to_data(&self) -> Data {
        match self {
            crate::raft::model::Says::AskVote { last } => {
                Data::Variant("AskVote", vec![("last", last.to_data())])
            }
            crate::raft::model::Says::Vote { yes } => {
                Data::Variant("Vote", vec![("yes", yes.to_data())])
            }
            crate::raft::model::Says::Append { after, entries, commit } => {
                Data::Variant(
                    "Append",
                    vec![
                        ("after", after.to_data()),
                        ("entries", entries.to_data()),
                        ("commit", commit.to_data()),
                    ],
                )
            }
            crate::raft::model::Says::Appended { upto } => {
                Data::Variant("Appended", vec![("upto", upto.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "AskVote" => {
                Some(crate::raft::model::Says::AskVote {
                    last: AsData::from_data(d.field_at(0, "last")?)?,
                })
            }
            "Vote" => {
                Some(crate::raft::model::Says::Vote {
                    yes: AsData::from_data(d.field_at(0, "yes")?)?,
                })
            }
            "Append" => {
                Some(crate::raft::model::Says::Append {
                    after: AsData::from_data(d.field_at(0, "after")?)?,
                    entries: AsData::from_data(d.field_at(1, "entries")?)?,
                    commit: AsData::from_data(d.field_at(2, "commit")?)
                        .filter(|v: &Int| crate::conform::index(v).unwrap_or(false))?,
                })
            }
            "Appended" => {
                Some(crate::raft::model::Says::Appended {
                    upto: AsData::from_data(d.field_at(0, "upto")?)
                        .filter(|v: &Opt<Int>| {
                            crate::conform::option_index(v).unwrap_or(false)
                        })?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::raft::model::Message {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("from", Int::from(self.from).to_data()),
                ("to", Int::from(self.to).to_data()),
                ("term", self.term.to_data()),
                ("says", self.says.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::model::Message {
            from: AsData::from_data(d.field_at(0, "from")?)
                .filter(|v: &Int| crate::conform::server_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            to: AsData::from_data(d.field_at(1, "to")?)
                .filter(|v: &Int| crate::conform::server_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            term: AsData::from_data(d.field_at(2, "term")?)
                .filter(|v: &Int| crate::conform::term(v).unwrap_or(false))?,
            says: AsData::from_data(d.field_at(3, "says")?)?,
        })
    }
}

impl AsData for crate::raft::server::Turn {
    fn to_data(&self) -> Data {
        Data::Record(vec![("now", self.now.to_data()), ("says", self.says.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::raft::server::Turn {
            now: AsData::from_data(d.field_at(0, "now")?)?,
            says: AsData::from_data(d.field_at(1, "says")?)?,
        })
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(vec![("me", w.me.to_data()), ("here", w.here.to_data())])
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(w: World, d: &Data) -> Option<World> {
    Some(World {
        me: AsData::from_data(d.field("me")?)?,
        here: AsData::from_data(d.field("here")?)?,
        ..w
    })
}

/// The app `apps.rust.RaftRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "RaftRust",
    executable: "raft",
    variables: "RAFT",
    qualified: "apps.rust.RaftRust",
    module: "apps.rust",
    target: Some("rust"),
    shape: None,
    notes: &[
        Note {
            library: "peer",
            name: "serves",
            args: &[],
        },
        Note {
            library: "cli",
            name: "bin",
            args: &[
                NoteArg {
                    param: "name",
                    value: NoteValue::Text("raft"),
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
                                value: NoteValue::Text("raft.json"),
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
                Decl::Rule(1),
                Decl::Rule(2),
                Decl::Rule(3),
                Decl::Rule(4),
                Decl::Rule(5),
                Decl::Rule(6),
                Decl::Rule(7),
            ],
        },
    ],
    rules: &[
        Rule {
            name: "done",
            qualified: "raft.node.done",
            why: None,
            params: &[
                Param {
                    name: "turn",
                    ty: &TY_TURN,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[],
            writes: true,
            call: call_done_0,
        },
        Rule {
            name: "start",
            qualified: "raft.node.start",
            why: Some(
                "a process that starts has what was stored, and nothing else (§5.5)",
            ),
            params: &[
                Param {
                    name: "no",
                    ty: &TY_SERVER_NO,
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
                            value: NoteValue::Text("start"),
                        },
                    ],
                },
            ],
            uses: &["me.write", "here.write"],
            writes: true,
            call: call_start_1,
        },
        Rule {
            name: "time_out",
            qualified: "raft.node.time_out",
            why: Some(
                "the clock says that no word came from a leader for too long (§5.2)",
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
                            value: NoteValue::Text("time_out"),
                        },
                    ],
                },
            ],
            uses: &["me.read", "here.write", "out.write"],
            writes: true,
            call: call_time_out_2,
        },
        Rule {
            name: "beat",
            qualified: "raft.node.beat",
            why: Some("the clock says that it is time to tell the others (§5.2)"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("beat"),
                        },
                    ],
                },
            ],
            uses: &["me.read", "here.write", "out.write"],
            writes: true,
            call: call_beat_3,
        },
        Rule {
            name: "hear",
            qualified: "raft.node.hear",
            why: Some("a line of another server"),
            params: &[
                Param {
                    name: "line",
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
                            value: NoteValue::Text("hear"),
                        },
                    ],
                },
            ],
            uses: &["me.read", "here.write", "out.write"],
            writes: true,
            call: call_hear_4,
        },
        Rule {
            name: "ask",
            qualified: "raft.node.ask",
            why: Some(
                "a client asks for a value to be appended; whoever does not lead sends it on (§5.1)",
            ),
            params: &[
                Param {
                    name: "value",
                    ty: &TY_VALUE,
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
                            value: NoteValue::Text("ask"),
                        },
                    ],
                },
            ],
            uses: &["me.read", "here.write", "out.write"],
            writes: true,
            call: call_ask_5,
        },
        Rule {
            name: "change",
            qualified: "raft.node.change",
            why: Some("somebody asks for one server more, or one less (D§4.1)"),
            params: &[
                Param {
                    name: "who",
                    ty: &TY_SERVER_NO,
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
                            value: NoteValue::Text("change"),
                        },
                    ],
                },
            ],
            uses: &["me.read", "here.write", "out.write"],
            writes: true,
            call: call_change_6,
        },
        Rule {
            name: "show",
            qualified: "raft.node.show",
            why: Some(
                "what this server is, for whoever looks on: its role, its term, how much is committed, and its log",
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
            uses: &["here.read", "out.write"],
            writes: false,
            call: call_show_7,
        },
    ],
    fns: &[],
    externs: &[],
    states: &[
        State {
            key: "me",
            qualified: "raft.node.me",
            ty: &TY_SERVER_NO,
        },
        State {
            key: "here",
            qualified: "raft.node.here",
            ty: &TY_SERVER,
        },
    ],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[
        ("raft.node.start", &[("no", "ServerNo: 1 to 5")]),
        ("raft.node.hear", &[("line", "Text")]),
        ("raft.node.ask", &[("value", "Value: 0 to 9")]),
        ("raft.node.change", &[("who", "ServerNo: 1 to 5")]),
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

/// `Turn`.
pub static TY_TURN: Ty = Ty {
    name: "Turn",
    wanted: "Turn",
    shape: Shape::Record(&[("now", &TY_SERVER), ("says", &TY_LIST_MESSAGE)]),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::server::Turn>(d, |_| true),
};

/// `Server`.
pub static TY_SERVER: Ty = Ty {
    name: "Server",
    wanted: "Server",
    shape: Shape::Record(
        &[("kept", &TY_KEPT), ("role", &TY_ROLE), ("commit", &TY_INDEX)],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Server>(d, |_| true),
};

/// `Kept`.
pub static TY_KEPT: Ty = Ty {
    name: "Kept",
    wanted: "Kept",
    shape: Shape::Record(
        &[("term", &TY_TERM), ("vote", &TY_OPTION_SERVER_NO), ("log", &TY_LIST_ENTRY)],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Kept>(d, |_| true),
};

/// `Term`.
pub static TY_TERM: Ty = Ty {
    name: "Term",
    wanted: "Int where self >= 0",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::term(v).unwrap_or(false)),
};

/// `Option[ServerNo]`.
pub static TY_OPTION_SERVER_NO: Ty = Ty {
    name: "Option[ServerNo]",
    wanted: "Option[1..=5]",
    shape: Shape::Option(&TY_SERVER_NO),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<Int>,
    >(d, |v| crate::conform::option_server_no(v).unwrap_or(false)),
};

/// `ServerNo`.
pub static TY_SERVER_NO: Ty = Ty {
    name: "ServerNo",
    wanted: "1..=5",
    shape: Shape::Int,
    range: Some((1, 5)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::server_no(v).unwrap_or(false)),
};

/// `List[Entry]`.
pub static TY_LIST_ENTRY: Ty = Ty {
    name: "List[Entry]",
    wanted: "List[Entry]",
    shape: Shape::List(&TY_ENTRY),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::raft::model::Entry>>(d, |_| true),
};

/// `Entry`.
pub static TY_ENTRY: Ty = Ty {
    name: "Entry",
    wanted: "Entry",
    shape: Shape::Record(&[("term", &TY_TERM), ("what", &TY_WHAT)]),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Entry>(d, |_| true),
};

/// `What`.
pub static TY_WHAT: Ty = Ty {
    name: "What",
    wanted: "What",
    shape: Shape::Sum(
        &[("Put", &[("value", &TY_VALUE)]), ("Cluster", &[("of", &TY_MEMBERS)])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::What>(d, |_| true),
};

/// `Value`.
pub static TY_VALUE: Ty = Ty {
    name: "Value",
    wanted: "0..=9",
    shape: Shape::Int,
    range: Some((0, 9)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::value(v).unwrap_or(false)),
};

/// `Members`.
pub static TY_MEMBERS: Ty = Ty {
    name: "Members",
    wanted: "Set[1..=5] where self.size > 0",
    shape: Shape::Set(&TY_SERVER_NO),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeSet<Int>,
    >(d, |v| crate::conform::members(v).unwrap_or(false)),
};

/// `Role`.
pub static TY_ROLE: Ty = Ty {
    name: "Role",
    wanted: "Role",
    shape: Shape::Sum(
        &[
            ("Follower", &[]),
            ("Candidate", &[("votes", &TY_SET_SERVER_NO)]),
            (
                "Leader",
                &[("next", &TY_MAP_SERVER_NO_INDEX), ("held", &TY_MAP_SERVER_NO_INDEX)],
            ),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Role>(d, |_| true),
};

/// `Set[ServerNo]`.
pub static TY_SET_SERVER_NO: Ty = Ty {
    name: "Set[ServerNo]",
    wanted: "Set[1..=5]",
    shape: Shape::Set(&TY_SERVER_NO),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeSet<Int>,
    >(d, |v| crate::conform::set_server_no(v).unwrap_or(false)),
};

/// `Map[ServerNo, Index]`.
pub static TY_MAP_SERVER_NO_INDEX: Ty = Ty {
    name: "Map[ServerNo, Index]",
    wanted: "Map[1..=5, Int where self >= 0]",
    shape: Shape::Map(&TY_SERVER_NO, &TY_INDEX),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Int, Int>,
    >(d, |v| crate::conform::map_server_no_index(v).unwrap_or(false)),
};

/// `Index`.
pub static TY_INDEX: Ty = Ty {
    name: "Index",
    wanted: "Int where self >= 0",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::index(v).unwrap_or(false)),
};

/// `List[Message]`.
pub static TY_LIST_MESSAGE: Ty = Ty {
    name: "List[Message]",
    wanted: "List[Message]",
    shape: Shape::List(&TY_MESSAGE),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::raft::model::Message>>(d, |_| true),
};

/// `Message`.
pub static TY_MESSAGE: Ty = Ty {
    name: "Message",
    wanted: "Message",
    shape: Shape::Record(
        &[
            ("from", &TY_SERVER_NO),
            ("to", &TY_SERVER_NO),
            ("term", &TY_TERM),
            ("says", &TY_SAYS),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Message>(d, |_| true),
};

/// `Says`.
pub static TY_SAYS: Ty = Ty {
    name: "Says",
    wanted: "Says",
    shape: Shape::Sum(
        &[
            ("AskVote", &[("last", &TY_PLACE)]),
            ("Vote", &[("yes", &TY_BOOL)]),
            (
                "Append",
                &[
                    ("after", &TY_PLACE),
                    ("entries", &TY_LIST_ENTRY),
                    ("commit", &TY_INDEX),
                ],
            ),
            ("Appended", &[("upto", &TY_OPTION_INDEX)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Says>(d, |_| true),
};

/// `Place`.
pub static TY_PLACE: Ty = Ty {
    name: "Place",
    wanted: "Place",
    shape: Shape::Record(&[("term", &TY_TERM), ("index", &TY_INDEX)]),
    range: None,
    admits: |d| rt::data::admits::<crate::raft::model::Place>(d, |_| true),
};

/// `Bool`.
pub static TY_BOOL: Ty = Ty {
    name: "Bool",
    wanted: "Bool",
    shape: Shape::Bool,
    range: None,
    admits: |d| rt::data::admits::<bool>(d, |_| true),
};

/// `Option[Index]`.
pub static TY_OPTION_INDEX: Ty = Ty {
    name: "Option[Index]",
    wanted: "Option[Int where self >= 0]",
    shape: Shape::Option(&TY_INDEX),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<Int>,
    >(d, |v| crate::conform::option_index(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};
