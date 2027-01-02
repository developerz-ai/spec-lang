//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Hidden, Note, NoteArg, NoteValue, Param, Read, Rule,
};

fn call_fly_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "points")?;
    let a1 = rt::app::arg_or_default::<Opt<Int>>(args, 1, "wind")?;
    Ok(crate::drone::log::fly(m, &a0, a1)?.to_data())
}

/// What the app stores of a world: each state by its key.
fn world_data(_w: &World) -> Data {
    Data::Record(vec![])
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(w: World, _d: &Data) -> Option<World> {
    Some(World { ..w })
}

/// The app `apps.rust.DroneRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "DroneRust",
    executable: "drone",
    variables: "DRONE",
    qualified: "apps.rust.DroneRust",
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
                    value: NoteValue::Text("drone"),
                },
            ],
        },
    ],
    params: &[
        AppParam {
            name: "rules",
            decls: &[Decl::Rule(0)],
        },
    ],
    rules: &[
        Rule {
            name: "fly",
            qualified: "drone.log.fly",
            why: Some(
                "hovers at the first point, flies through the others in their order, and says ten times a second where it is",
            ),
            params: &[
                Param {
                    name: "points",
                    ty: &TY_TEXT,
                    has_default: false,
                },
                Param {
                    name: "wind",
                    ty: &TY_OPTION_SEED,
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
                            value: NoteValue::Text("fly"),
                        },
                    ],
                },
            ],
            uses: &["out.write"],
            writes: false,
            call: call_fly_0,
        },
    ],
    fns: &[],
    externs: &[],
    states: &[],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[
        ("drone.log.fly", &[("points", "Text"), ("wind", "Seed: 1 to 2147483646")]),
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

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `Option[Seed]`.
pub static TY_OPTION_SEED: Ty = Ty {
    name: "Option[Seed]",
    wanted: "Option[1..=2147483646]",
    shape: Shape::Option(&TY_SEED),
    range: None,
    admits: |d| rt::data::admits::<
        Opt<Int>,
    >(d, |v| crate::conform::option_seed(v).unwrap_or(false)),
};

/// `Seed`.
pub static TY_SEED: Ty = Ty {
    name: "Seed",
    wanted: "1..=2147483646",
    shape: Shape::Int,
    range: Some((1, 2147483646)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::seed(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};
