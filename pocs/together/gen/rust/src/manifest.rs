//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Hidden, Note, NoteArg, NoteValue, Param, Read, Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};

fn call_open_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "site")?;
    Ok(crate::together::terminal::open(m, a0)?.to_data())
}

fn call_edit_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "at")?;
    let a1 = rt::app::arg::<Int>(args, 1, "cut")?;
    let a2 = rt::app::arg::<String>(args, 2, "add")?;
    Ok(crate::together::terminal::edit(m, a0, a1, &a2)?.to_data())
}

fn call_undo_2(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::together::terminal::undo(m)?.to_data())
}

fn call_redo_3(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::together::terminal::redo(m)?.to_data())
}

fn call_hear_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "lines")?;
    Ok(crate::together::terminal::hear(m, &a0)?.to_data())
}

fn call_say_5(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::together::terminal::say(m)?.to_data())
}

fn call_show_6(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::together::terminal::show(m)?.to_data())
}

fn call_play_7(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "told")?;
    Ok(crate::together::terminal::play(m, &a0)?.to_data())
}

impl AsData for crate::together::desk::Desk {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("site", self.site.to_data()),
                ("done", self.done.to_data()),
                ("undone", self.undone.to_data()),
                ("text", self.text.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::desk::Desk {
            site: AsData::from_data(d.field_at(0, "site")?)
                .filter(|v: &Int| crate::conform::site(v).unwrap_or(false))?,
            done: AsData::from_data(d.field_at(1, "done")?)
                .filter(|v: &Vec<Int>| crate::conform::list_no(v).unwrap_or(false))?,
            undone: AsData::from_data(d.field_at(2, "undone")?)
                .filter(|v: &Vec<Int>| crate::conform::list_no(v).unwrap_or(false))?,
            text: AsData::from_data(d.field_at(3, "text")?)?,
        })
    }
}

impl AsData for crate::together::model::Name {
    fn to_data(&self) -> Data {
        Data::Record(vec![("by", self.by.to_data()), ("no", self.no.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::model::Name {
            by: AsData::from_data(d.field_at(0, "by")?)
                .filter(|v: &Int| crate::conform::site(v).unwrap_or(false))?,
            no: AsData::from_data(d.field_at(1, "no")?)
                .filter(|v: &Int| crate::conform::no(v).unwrap_or(false))?,
        })
    }
}

impl AsData for crate::together::model::Key {
    fn to_data(&self) -> Data {
        Data::Record(vec![("of", self.of.to_data()), ("nth", self.nth.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::model::Key {
            of: AsData::from_data(d.field_at(0, "of")?)?,
            nth: AsData::from_data(d.field_at(1, "nth")?)
                .filter(|v: &Int| crate::conform::int_where2(v).unwrap_or(false))?,
        })
    }
}

impl AsData for crate::together::model::Cell {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("key", self.key.to_data()),
                ("char", self.char.to_data()),
                ("after", self.after.to_data()),
                ("before", self.before.to_data()),
                ("erased_by", self.erased_by.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::model::Cell {
            key: AsData::from_data(d.field_at(0, "key")?)?,
            char: AsData::from_data(d.field_at(1, "char")?)
                .filter(|v: &String| crate::conform::text_where3(v).unwrap_or(false))?,
            after: AsData::from_data(d.field_at(2, "after")?)?,
            before: AsData::from_data(d.field_at(3, "before")?)?,
            erased_by: AsData::from_data(d.field_at(4, "erased_by")?)?,
        })
    }
}

impl AsData for crate::together::model::Act {
    fn to_data(&self) -> Data {
        match self {
            crate::together::model::Act::Edit { erased, typed, after, before } => {
                Data::Variant(
                    "Edit",
                    vec![
                        ("erased", erased.to_data()),
                        ("typed", typed.to_data()),
                        ("after", after.to_data()),
                        ("before", before.to_data()),
                    ],
                )
            }
            crate::together::model::Act::Undo { no } => {
                Data::Variant("Undo", vec![("no", no.to_data())])
            }
            crate::together::model::Act::Redo { no } => {
                Data::Variant("Redo", vec![("no", no.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Edit" => {
                Some(crate::together::model::Act::Edit {
                    erased: AsData::from_data(d.field_at(0, "erased")?)?,
                    typed: AsData::from_data(d.field_at(1, "typed")?)?,
                    after: AsData::from_data(d.field_at(2, "after")?)?,
                    before: AsData::from_data(d.field_at(3, "before")?)?,
                })
            }
            "Undo" => {
                Some(crate::together::model::Act::Undo {
                    no: AsData::from_data(d.field_at(0, "no")?)
                        .filter(|v: &Int| crate::conform::no(v).unwrap_or(false))?,
                })
            }
            "Redo" => {
                Some(crate::together::model::Act::Redo {
                    no: AsData::from_data(d.field_at(0, "no")?)
                        .filter(|v: &Int| crate::conform::no(v).unwrap_or(false))?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::together::model::Change {
    fn to_data(&self) -> Data {
        Data::Record(vec![("name", self.name.to_data()), ("act", self.act.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::model::Change {
            name: AsData::from_data(d.field_at(0, "name")?)?,
            act: AsData::from_data(d.field_at(1, "act")?)?,
        })
    }
}

impl AsData for crate::together::shared::Shared {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("line", self.line.to_data()),
                ("taken_back", self.taken_back.to_data()),
                ("heard", self.heard.to_data()),
                ("waiting", self.waiting.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::together::shared::Shared {
            line: AsData::from_data(d.field_at(0, "line")?)?,
            taken_back: AsData::from_data(d.field_at(1, "taken_back")?)?,
            heard: AsData::from_data(d.field_at(2, "heard")?)
                .filter(|v: &BTreeMap<Int, Int>| {
                    crate::conform::map_site_no(v).unwrap_or(false)
                })?,
            waiting: AsData::from_data(d.field_at(3, "waiting")?)?,
        })
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(vec![("mine", w.mine.to_data()), ("log", w.log.to_data())])
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(w: World, d: &Data) -> Option<World> {
    Some(World {
        mine: AsData::from_data(d.field("mine")?)?,
        log: AsData::from_data(d.field("log")?)?,
        ..w
    })
}

/// The app `apps.rust.TogetherRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "TogetherRust",
    executable: "together",
    variables: "TOGETHER",
    qualified: "apps.rust.TogetherRust",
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
                    value: NoteValue::Text("together"),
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
                                value: NoteValue::Text(".together.json"),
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
                Decl::Rule(0),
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
            name: "open",
            qualified: "together.terminal.open",
            why: Some(
                "two people with one number would name two characters alike, so everybody takes their own before they type",
            ),
            params: &[
                Param {
                    name: "site",
                    ty: &TY_SITE,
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
                            value: NoteValue::Text("open"),
                        },
                    ],
                },
            ],
            uses: &["mine.write"],
            writes: true,
            call: call_open_0,
        },
        Rule {
            name: "edit",
            qualified: "together.terminal.edit",
            why: Some(
                "the one thing an editor says: at this place so many characters go, and these come",
            ),
            params: &[
                Param {
                    name: "at",
                    ty: &TY_COUNT,
                    has_default: false,
                },
                Param {
                    name: "cut",
                    ty: &TY_COUNT,
                    has_default: false,
                },
                Param {
                    name: "add",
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
                            value: NoteValue::Text("edit"),
                        },
                    ],
                },
            ],
            uses: &["mine.write", "log.write", "out.write"],
            writes: true,
            call: call_edit_1,
        },
        Rule {
            name: "undo",
            qualified: "together.terminal.undo",
            why: Some("one's own last step back, whatever others did since"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("undo"),
                        },
                    ],
                },
            ],
            uses: &["mine.write", "log.write", "out.write"],
            writes: true,
            call: call_undo_2,
        },
        Rule {
            name: "redo",
            qualified: "together.terminal.redo",
            why: Some("and forward again"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("redo"),
                        },
                    ],
                },
            ],
            uses: &["mine.write", "log.write", "out.write"],
            writes: true,
            call: call_redo_3,
        },
        Rule {
            name: "hear",
            qualified: "together.terminal.hear",
            why: Some(
                "what others printed, in any order and as often as one likes; one line that is no change refuses them all",
            ),
            params: &[
                Param {
                    name: "lines",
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
            uses: &["mine.write", "log.write"],
            writes: true,
            call: call_hear_4,
        },
        Rule {
            name: "say",
            qualified: "together.terminal.say",
            why: Some("everything heard so far, for somebody who missed it"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "cli",
                    name: "cli",
                    args: &[
                        NoteArg {
                            param: "command",
                            value: NoteValue::Text("say"),
                        },
                    ],
                },
            ],
            uses: &["mine.read", "log.read", "out.write"],
            writes: false,
            call: call_say_5,
        },
        Rule {
            name: "show",
            qualified: "together.terminal.show",
            why: Some("the text as this person reads it"),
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
            uses: &["mine.read", "out.write"],
            writes: false,
            call: call_show_6,
        },
        Rule {
            name: "play",
            qualified: "together.terminal.play",
            why: Some("a whole history at once, by itself: how the vectors are judged"),
            params: &[
                Param {
                    name: "told",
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
            uses: &["out.write"],
            writes: false,
            call: call_play_7,
        },
    ],
    fns: &[],
    externs: &[],
    states: &[
        State {
            key: "mine",
            qualified: "together.terminal.mine",
            ty: &TY_OPTION_DESK,
        },
        State {
            key: "log",
            qualified: "together.terminal.log",
            ty: &TY_LIST_CHANGE,
        },
    ],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[
        ("together.terminal.open", &[("site", "Site, such as 7")]),
        (
            "together.terminal.edit",
            &[("at", "Count, such as 7"), ("cut", "Count, such as 7"), ("add", "Text")],
        ),
        ("together.terminal.hear", &[("lines", "Text")]),
        ("together.terminal.play", &[("told", "Text")]),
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

/// `Site`.
pub static TY_SITE: Ty = Ty {
    name: "Site",
    wanted: "Int where self >= 1",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::site(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `Count`.
pub static TY_COUNT: Ty = Ty {
    name: "Count",
    wanted: "Int where self >= 0",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::count(v).unwrap_or(false)),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `Option[Desk]`.
pub static TY_OPTION_DESK: Ty = Ty {
    name: "Option[Desk]",
    wanted: "Option[Desk]",
    shape: Shape::Option(&TY_DESK),
    range: None,
    admits: |d| rt::data::admits::<Opt<crate::together::desk::Desk>>(d, |_| true),
};

/// `Desk`.
pub static TY_DESK: Ty = Ty {
    name: "Desk",
    wanted: "Desk",
    shape: Shape::Record(
        &[
            ("site", &TY_SITE),
            ("done", &TY_LIST_NO),
            ("undone", &TY_LIST_NO),
            ("text", &TY_SHARED),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::together::desk::Desk>(d, |_| true),
};

/// `List[No]`.
pub static TY_LIST_NO: Ty = Ty {
    name: "List[No]",
    wanted: "List[Int where self >= 1]",
    shape: Shape::List(&TY_NO),
    range: None,
    admits: |d| rt::data::admits::<
        Vec<Int>,
    >(d, |v| crate::conform::list_no(v).unwrap_or(false)),
};

/// `No`.
pub static TY_NO: Ty = Ty {
    name: "No",
    wanted: "Int where self >= 1",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::no(v).unwrap_or(false)),
};

/// `Shared`.
pub static TY_SHARED: Ty = Ty {
    name: "Shared",
    wanted: "Shared",
    shape: Shape::Record(
        &[
            ("line", &TY_LIST_CELL),
            ("taken_back", &TY_SET_NAME),
            ("heard", &TY_MAP_SITE_NO),
            ("waiting", &TY_SET_CHANGE),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::together::shared::Shared>(d, |_| true),
};

/// `List[Cell]`.
pub static TY_LIST_CELL: Ty = Ty {
    name: "List[Cell]",
    wanted: "List[Cell]",
    shape: Shape::List(&TY_CELL),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::together::model::Cell>>(d, |_| true),
};

/// `Cell`.
pub static TY_CELL: Ty = Ty {
    name: "Cell",
    wanted: "Cell",
    shape: Shape::Record(
        &[
            ("key", &TY_KEY),
            ("char", &TY_TEXT_WHERE3),
            ("after", &TY_OPTION_KEY),
            ("before", &TY_OPTION_KEY),
            ("erased_by", &TY_SET_NAME),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::together::model::Cell>(d, |_| true),
};

/// `Key`.
pub static TY_KEY: Ty = Ty {
    name: "Key",
    wanted: "Key",
    shape: Shape::Record(&[("of", &TY_NAME), ("nth", &TY_INT_WHERE2)]),
    range: None,
    admits: |d| rt::data::admits::<crate::together::model::Key>(d, |_| true),
};

/// `Name`.
pub static TY_NAME: Ty = Ty {
    name: "Name",
    wanted: "Name",
    shape: Shape::Record(&[("by", &TY_SITE), ("no", &TY_NO)]),
    range: None,
    admits: |d| rt::data::admits::<crate::together::model::Name>(d, |_| true),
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

/// `Text where self.size == 1`.
pub static TY_TEXT_WHERE3: Ty = Ty {
    name: "Text where self.size == 1",
    wanted: "Text where self.size == 1",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::text_where3(v).unwrap_or(false)),
};

/// `Option[Key]`.
pub static TY_OPTION_KEY: Ty = Ty {
    name: "Option[Key]",
    wanted: "Option[Key]",
    shape: Shape::Option(&TY_KEY),
    range: None,
    admits: |d| rt::data::admits::<Opt<crate::together::model::Key>>(d, |_| true),
};

/// `Set[Name]`.
pub static TY_SET_NAME: Ty = Ty {
    name: "Set[Name]",
    wanted: "Set[Name]",
    shape: Shape::Set(&TY_NAME),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<crate::together::model::Name>>(d, |_| true),
};

/// `Map[Site, No]`.
pub static TY_MAP_SITE_NO: Ty = Ty {
    name: "Map[Site, No]",
    wanted: "Map[Int where self >= 1, Int where self >= 1]",
    shape: Shape::Map(&TY_SITE, &TY_NO),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Int, Int>,
    >(d, |v| crate::conform::map_site_no(v).unwrap_or(false)),
};

/// `Set[Change]`.
pub static TY_SET_CHANGE: Ty = Ty {
    name: "Set[Change]",
    wanted: "Set[Change]",
    shape: Shape::Set(&TY_CHANGE),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<crate::together::model::Change>>(d, |_| true),
};

/// `Change`.
pub static TY_CHANGE: Ty = Ty {
    name: "Change",
    wanted: "Change",
    shape: Shape::Record(&[("name", &TY_NAME), ("act", &TY_ACT)]),
    range: None,
    admits: |d| rt::data::admits::<crate::together::model::Change>(d, |_| true),
};

/// `Act`.
pub static TY_ACT: Ty = Ty {
    name: "Act",
    wanted: "Act",
    shape: Shape::Sum(
        &[
            (
                "Edit",
                &[
                    ("erased", &TY_LIST_KEY),
                    ("typed", &TY_TEXT),
                    ("after", &TY_OPTION_KEY),
                    ("before", &TY_OPTION_KEY),
                ],
            ),
            ("Undo", &[("no", &TY_NO)]),
            ("Redo", &[("no", &TY_NO)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::together::model::Act>(d, |_| true),
};

/// `List[Key]`.
pub static TY_LIST_KEY: Ty = Ty {
    name: "List[Key]",
    wanted: "List[Key]",
    shape: Shape::List(&TY_KEY),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::together::model::Key>>(d, |_| true),
};

/// `List[Change]`.
pub static TY_LIST_CHANGE: Ty = Ty {
    name: "List[Change]",
    wanted: "List[Change]",
    shape: Shape::List(&TY_CHANGE),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::together::model::Change>>(d, |_| true),
};
