//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Extern, Func, Hidden, Note, NoteArg, NoteValue, Param, Read,
    Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};

fn call_clear_background_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::model::Rgb>(args, 0, "color")?;
    Ok(crate::hop::screen::clear_background(m, a0)?.to_data())
}

fn call_begin_mode_3d_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Vec3>(args, 0, "eye")?;
    let a1 = rt::app::arg::<crate::hop::geom::Vec3>(args, 1, "target")?;
    Ok(crate::hop::screen::begin_mode_3d(m, a0, a1)?.to_data())
}

fn call_end_mode_3d_2(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::screen::end_mode_3d(m)?.to_data())
}

fn call_begin_lit_3(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "time")?;
    Ok(crate::hop::screen::begin_lit(m, a0)?.to_data())
}

fn call_end_lit_4(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::screen::end_lit(m)?.to_data())
}

fn call_draw_cube_5(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Box_>(args, 0, "box")?;
    let a1 = rt::app::arg::<crate::hop::model::Rgb>(args, 1, "color")?;
    Ok(crate::hop::screen::draw_cube(m, a0, a1)?.to_data())
}

fn call_draw_cube_wires_6(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Box_>(args, 0, "box")?;
    let a1 = rt::app::arg::<crate::hop::model::Rgb>(args, 1, "color")?;
    Ok(crate::hop::screen::draw_cube_wires(m, a0, a1)?.to_data())
}

fn call_draw_model_7(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::render::Asset>(args, 0, "asset")?;
    let a1 = rt::app::arg::<crate::hop::geom::Vec3>(args, 1, "at")?;
    let a2 = rt::app::arg::<Int>(args, 2, "yaw")?;
    Ok(crate::hop::screen::draw_model(m, a0, a1, a2)?.to_data())
}

fn call_draw_text_8(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "text")?;
    let a1 = rt::app::arg::<Int>(args, 1, "x")?;
    let a2 = rt::app::arg::<Int>(args, 2, "y")?;
    let a3 = rt::app::arg::<Int>(args, 3, "size")?;
    let a4 = rt::app::arg::<crate::hop::model::Rgb>(args, 4, "color")?;
    Ok(crate::hop::screen::draw_text(m, a0, a1, a2, a3, a4)?.to_data())
}

fn call_present_9(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::screen::present(m)?.to_data())
}

fn call_start_10(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Int>(args, 0, "level")?;
    Ok(crate::hop::world::start(m, a0)?.to_data())
}

fn call_lose_11(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "why")?;
    Ok(crate::hop::world::lose(m, &a0)?.to_data())
}

fn call_step_12(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::model::Pad>(args, 0, "pad")?;
    Ok(crate::hop::world::step(m, &a0)?.to_data())
}

fn fn_read_pad_0(_m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::screen::read_pad()?.to_data())
}

fn fn_dump_1(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::render::dump(m)?.to_data())
}

fn fn_summary_2(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::hop::world::summary(m)?.to_data())
}

fn fn_vec_text_3(_m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Vec3>(args, 0, "v")?;
    Ok(crate::hop::geom::vec_text(&a0)?.to_data())
}

fn fn_body_4(_m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Vec3>(args, 0, "at")?;
    Ok(crate::hop::physics::body(&a0)?.to_data())
}

fn fn_asset_name_5(_m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::render::Asset>(args, 0, "a")?;
    Ok(crate::hop::render::asset_name(&a0)?.to_data())
}

fn fn_rgb_text_6(_m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::model::Rgb>(args, 0, "c")?;
    Ok(crate::hop::render::rgb_text(&a0)?.to_data())
}

fn fn_far_7(_m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::hop::geom::Vec3>(args, 0, "at")?;
    Ok(crate::hop::world::far(&a0)?.to_data())
}

impl AsData for crate::hop::geom::Vec3 {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("x", Int::from(self.x).to_data()),
                ("y", Int::from(self.y).to_data()),
                ("z", Int::from(self.z).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::geom::Vec3 {
            x: AsData::from_data(d.field_at(0, "x")?)
                .filter(|v: &Int| crate::conform::sub(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            y: AsData::from_data(d.field_at(1, "y")?)
                .filter(|v: &Int| crate::conform::sub(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            z: AsData::from_data(d.field_at(2, "z")?)
                .filter(|v: &Int| crate::conform::sub(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::hop::geom::Box_ {
    fn to_data(&self) -> Data {
        Data::Record(vec![("lo", self.lo.to_data()), ("hi", self.hi.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::geom::Box_ {
            lo: AsData::from_data(d.field_at(0, "lo")?)?,
            hi: AsData::from_data(d.field_at(1, "hi")?)?,
        })
    }
}

impl AsData for crate::hop::model::Pad {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("left", self.left.to_data()),
                ("right", self.right.to_data()),
                ("forward", self.forward.to_data()),
                ("back", self.back.to_data()),
                ("jump", self.jump.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Pad {
            left: AsData::from_data(d.field_at(0, "left")?)?,
            right: AsData::from_data(d.field_at(1, "right")?)?,
            forward: AsData::from_data(d.field_at(2, "forward")?)?,
            back: AsData::from_data(d.field_at(3, "back")?)?,
            jump: AsData::from_data(d.field_at(4, "jump")?)?,
        })
    }
}

impl AsData for crate::hop::model::Rgb {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("r", Int::from(self.r).to_data()),
                ("g", Int::from(self.g).to_data()),
                ("b", Int::from(self.b).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Rgb {
            r: AsData::from_data(d.field_at(0, "r")?)
                .filter(|v: &Int| crate::conform::range_0_255(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            g: AsData::from_data(d.field_at(1, "g")?)
                .filter(|v: &Int| crate::conform::range_0_255(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            b: AsData::from_data(d.field_at(2, "b")?)
                .filter(|v: &Int| crate::conform::range_0_255(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::hop::model::Solid {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![("box", self.r#box.to_data()), ("color", self.color.to_data())],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Solid {
            r#box: AsData::from_data(d.field_at(0, "box")?)?,
            color: AsData::from_data(d.field_at(1, "color")?)?,
        })
    }
}

impl AsData for crate::hop::model::Mover {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("no", self.no.to_data()),
                ("home", self.home.to_data()),
                ("step", self.step.to_data()),
                ("span", Int::from(self.span).to_data()),
                ("color", self.color.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Mover {
            no: AsData::from_data(d.field_at(0, "no")?)?,
            home: AsData::from_data(d.field_at(1, "home")?)?,
            step: AsData::from_data(d.field_at(2, "step")?)?,
            span: AsData::from_data(d.field_at(3, "span")?)
                .filter(|v: &Int| crate::conform::range_1_1024(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            color: AsData::from_data(d.field_at(4, "color")?)?,
        })
    }
}

impl AsData for crate::hop::model::Gem {
    fn to_data(&self) -> Data {
        Data::Record(vec![("no", self.no.to_data()), ("at", self.at.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Gem {
            no: AsData::from_data(d.field_at(0, "no")?)?,
            at: AsData::from_data(d.field_at(1, "at")?)?,
        })
    }
}

impl AsData for crate::hop::model::Crawler {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("no", self.no.to_data()),
                ("at", self.at.to_data()),
                ("lo", Int::from(self.lo).to_data()),
                ("hi", Int::from(self.hi).to_data()),
                ("dir", Int::from(self.dir).to_data()),
                ("speed", Int::from(self.speed).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Crawler {
            no: AsData::from_data(d.field_at(0, "no")?)?,
            at: AsData::from_data(d.field_at(1, "at")?)?,
            lo: AsData::from_data(d.field_at(2, "lo")?)
                .filter(|v: &Int| crate::conform::sub(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            hi: AsData::from_data(d.field_at(3, "hi")?)
                .filter(|v: &Int| crate::conform::sub(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            dir: AsData::from_data(d.field_at(4, "dir")?)
                .filter(|v: &Int| crate::conform::range_minus1_1(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            speed: AsData::from_data(d.field_at(5, "speed")?)
                .filter(|v: &Int| crate::conform::range_1_8(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::hop::model::Level {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("name", self.name.to_data()),
                ("start", self.start.to_data()),
                ("solids", self.solids.to_data()),
                ("movers", self.movers.to_data()),
                ("gems", self.gems.to_data()),
                ("crawlers", self.crawlers.to_data()),
                ("goal", self.goal.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Level {
            name: AsData::from_data(d.field_at(0, "name")?)?,
            start: AsData::from_data(d.field_at(1, "start")?)?,
            solids: AsData::from_data(d.field_at(2, "solids")?)?,
            movers: AsData::from_data(d.field_at(3, "movers")?)?,
            gems: AsData::from_data(d.field_at(4, "gems")?)?,
            crawlers: AsData::from_data(d.field_at(5, "crawlers")?)?,
            goal: AsData::from_data(d.field_at(6, "goal")?)?,
        })
    }
}

impl AsData for crate::hop::model::Mode {
    fn to_data(&self) -> Data {
        match self {
            crate::hop::model::Mode::Playing => Data::Variant("Playing", Vec::new()),
            crate::hop::model::Mode::Won => Data::Variant("Won", Vec::new()),
            crate::hop::model::Mode::Lost => Data::Variant("Lost", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Playing" => Some(crate::hop::model::Mode::Playing),
            "Won" => Some(crate::hop::model::Mode::Won),
            "Lost" => Some(crate::hop::model::Mode::Lost),
            _ => None,
        }
    }
}

impl AsData for crate::hop::model::Player {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("at", self.at.to_data()),
                ("vel", self.vel.to_data()),
                ("grounded", self.grounded.to_data()),
                ("coyote", Int::from(self.coyote).to_data()),
                ("jump_held", self.jump_held.to_data()),
                ("riding", self.riding.to_data()),
                ("yaw", Int::from(self.yaw).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::hop::model::Player {
            at: AsData::from_data(d.field_at(0, "at")?)?,
            vel: AsData::from_data(d.field_at(1, "vel")?)?,
            grounded: AsData::from_data(d.field_at(2, "grounded")?)?,
            coyote: AsData::from_data(d.field_at(3, "coyote")?)
                .filter(|v: &Int| crate::conform::range_0_6(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            jump_held: AsData::from_data(d.field_at(4, "jump_held")?)?,
            riding: AsData::from_data(d.field_at(5, "riding")?)?,
            yaw: AsData::from_data(d.field_at(6, "yaw")?)
                .filter(|v: &Int| crate::conform::range_0_359(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::hop::render::Asset {
    fn to_data(&self) -> Data {
        match self {
            crate::hop::render::Asset::PipMesh => Data::Variant("PipMesh", Vec::new()),
            crate::hop::render::Asset::CrawlerMesh => {
                Data::Variant("CrawlerMesh", Vec::new())
            }
            crate::hop::render::Asset::GemMesh => Data::Variant("GemMesh", Vec::new()),
            crate::hop::render::Asset::FlagMesh => Data::Variant("FlagMesh", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "PipMesh" => Some(crate::hop::render::Asset::PipMesh),
            "CrawlerMesh" => Some(crate::hop::render::Asset::CrawlerMesh),
            "GemMesh" => Some(crate::hop::render::Asset::GemMesh),
            "FlagMesh" => Some(crate::hop::render::Asset::FlagMesh),
            _ => None,
        }
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(
        vec![
            ("stage", w.stage.to_data()),
            ("ticks", w.ticks.to_data()),
            ("player", w.player.to_data()),
            ("taken", w.taken.to_data()),
            ("crawlers", w.crawlers.to_data()),
            ("lives", w.lives.to_data()),
            ("mode", w.mode.to_data()),
        ],
    )
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(_w: World, d: &Data) -> Option<World> {
    Some(World {
        stage: AsData::from_data(d.field("stage")?)?,
        ticks: AsData::from_data(d.field("ticks")?)?,
        player: AsData::from_data(d.field("player")?)?,
        taken: AsData::from_data(d.field("taken")?)?,
        crawlers: AsData::from_data(d.field("crawlers")?)?,
        lives: AsData::from_data(d.field("lives")?)?,
        mode: AsData::from_data(d.field("mode")?)?,
    })
}

/// The app `apps.rust.SkyhopRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "SkyhopRust",
    executable: "skyhop",
    variables: "SKYHOP",
    qualified: "apps.rust.SkyhopRust",
    module: "apps.rust",
    target: Some("rust"),
    shape: Some("game"),
    notes: &[
        Note {
            library: "game",
            name: "bin",
            args: &[
                NoteArg {
                    param: "name",
                    value: NoteValue::Text("skyhop"),
                },
            ],
        },
        Note {
            library: "game",
            name: "window",
            args: &[
                NoteArg {
                    param: "width",
                    value: NoteValue::Int(960),
                },
                NoteArg {
                    param: "height",
                    value: NoteValue::Int(540),
                },
                NoteArg {
                    param: "title",
                    value: NoteValue::Text("Skyhop"),
                },
            ],
        },
    ],
    params: &[
        AppParam {
            name: "start",
            decls: &[Decl::Rule(10)],
        },
        AppParam {
            name: "tick",
            decls: &[Decl::Rule(12)],
        },
        AppParam {
            name: "input",
            decls: &[Decl::Fn(0)],
        },
        AppParam {
            name: "frame",
            decls: &[Decl::Rule(9)],
        },
        AppParam {
            name: "dump",
            decls: &[Decl::Fn(1)],
        },
        AppParam {
            name: "report",
            decls: &[Decl::Fn(2)],
        },
    ],
    rules: &[
        Rule {
            name: "clear_background",
            qualified: "hop.screen.clear_background",
            why: None,
            params: &[
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_clear_background_0,
        },
        Rule {
            name: "begin_mode_3d",
            qualified: "hop.screen.begin_mode_3d",
            why: Some("a perspective camera, y up, 45 degrees of vertical view"),
            params: &[
                Param {
                    name: "eye",
                    ty: &TY_VEC3,
                    has_default: false,
                },
                Param {
                    name: "target",
                    ty: &TY_VEC3,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_begin_mode_3d_1,
        },
        Rule {
            name: "end_mode_3d",
            qualified: "hop.screen.end_mode_3d",
            why: None,
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_end_mode_3d_2,
        },
        Rule {
            name: "begin_lit",
            qualified: "hop.screen.begin_lit",
            why: Some(
                "the lit shader for the whole 3D pass; its one uniform is the tick count",
            ),
            params: &[
                Param {
                    name: "time",
                    ty: &TY_INT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_begin_lit_3,
        },
        Rule {
            name: "end_lit",
            qualified: "hop.screen.end_lit",
            why: None,
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_end_lit_4,
        },
        Rule {
            name: "draw_cube",
            qualified: "hop.screen.draw_cube",
            why: None,
            params: &[
                Param {
                    name: "box",
                    ty: &TY_BOX,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_draw_cube_5,
        },
        Rule {
            name: "draw_cube_wires",
            qualified: "hop.screen.draw_cube_wires",
            why: None,
            params: &[
                Param {
                    name: "box",
                    ty: &TY_BOX,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_draw_cube_wires_6,
        },
        Rule {
            name: "draw_model",
            qualified: "hop.screen.draw_model",
            why: None,
            params: &[
                Param {
                    name: "asset",
                    ty: &TY_ASSET,
                    has_default: false,
                },
                Param {
                    name: "at",
                    ty: &TY_VEC3,
                    has_default: false,
                },
                Param {
                    name: "yaw",
                    ty: &TY_RANGE_0_359,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_draw_model_7,
        },
        Rule {
            name: "draw_text",
            qualified: "hop.screen.draw_text",
            why: None,
            params: &[
                Param {
                    name: "text",
                    ty: &TY_TEXT,
                    has_default: false,
                },
                Param {
                    name: "x",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "y",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "size",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["screen.write"],
            writes: false,
            call: call_draw_text_8,
        },
        Rule {
            name: "present",
            qualified: "hop.screen.present",
            why: Some(
                "the frame as data goes to raylib in its own order: background, 3D pass under the lit shader, then the HUD",
            ),
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "screen.write",
                "world.stage.read",
                "world.ticks.read",
                "world.player.read",
                "world.taken.read",
                "world.crawlers.read",
                "world.lives.read",
                "world.mode.read",
            ],
            writes: false,
            call: call_present_9,
        },
        Rule {
            name: "start",
            qualified: "hop.world.start",
            why: Some(
                "every level starts the same way: three lives, nothing taken, every crawler home",
            ),
            params: &[
                Param {
                    name: "level",
                    ty: &TY_LEVEL_NO,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "stage.write",
                "ticks.write",
                "player.write",
                "taken.write",
                "crawlers.write",
                "lives.write",
                "mode.write",
                "out.write",
            ],
            writes: true,
            call: call_start_10,
        },
        Rule {
            name: "lose",
            qualified: "hop.world.lose",
            why: Some(
                "a hit or a fall costs a life and sends the hero back to the start; the last one ends the game",
            ),
            params: &[
                Param {
                    name: "why",
                    ty: &TY_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[],
            writes: true,
            call: call_lose_11,
        },
        Rule {
            name: "step",
            qualified: "hop.world.step",
            why: Some(
                "one tick of play: carry, steer, jump, fall, then everything the hero touches",
            ),
            params: &[
                Param {
                    name: "pad",
                    ty: &TY_PAD,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "game",
                    name: "tick",
                    args: &[
                        NoteArg {
                            param: "rate",
                            value: NoteValue::Quantity(60, "Hz"),
                        },
                    ],
                },
            ],
            uses: &[
                "stage.read",
                "ticks.write",
                "player.write",
                "taken.write",
                "crawlers.write",
                "lives.write",
                "mode.write",
                "out.write",
            ],
            writes: true,
            call: call_step_12,
        },
    ],
    fns: &[
        Func {
            name: "read_pad",
            qualified: "hop.screen.read_pad",
            why: Some("arrows or WASD to run, space to jump"),
            params: &[],
            result: &TY_PAD,
            triggers: &[],
            call: fn_read_pad_0,
        },
        Func {
            name: "dump",
            qualified: "hop.render.dump",
            why: None,
            params: &[],
            result: &TY_LIST_TEXT,
            triggers: &[],
            call: fn_dump_1,
        },
        Func {
            name: "summary",
            qualified: "hop.world.summary",
            why: Some("one line that sums up a run, printed after the last tick"),
            params: &[],
            result: &TY_TEXT,
            triggers: &[],
            call: fn_summary_2,
        },
        Func {
            name: "vec_text",
            qualified: "hop.geom.vec_text",
            why: None,
            params: &[
                Param {
                    name: "v",
                    ty: &TY_VEC3,
                    has_default: false,
                },
            ],
            result: &TY_TEXT,
            triggers: &[],
            call: fn_vec_text_3,
        },
        Func {
            name: "body",
            qualified: "hop.physics.body",
            why: None,
            params: &[
                Param {
                    name: "at",
                    ty: &TY_VEC3,
                    has_default: false,
                },
            ],
            result: &TY_BOX,
            triggers: &[],
            call: fn_body_4,
        },
        Func {
            name: "asset_name",
            qualified: "hop.render.asset_name",
            why: None,
            params: &[
                Param {
                    name: "a",
                    ty: &TY_ASSET,
                    has_default: false,
                },
            ],
            result: &TY_TEXT,
            triggers: &[],
            call: fn_asset_name_5,
        },
        Func {
            name: "rgb_text",
            qualified: "hop.render.rgb_text",
            why: None,
            params: &[
                Param {
                    name: "c",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
            result: &TY_TEXT,
            triggers: &[],
            call: fn_rgb_text_6,
        },
        Func {
            name: "far",
            qualified: "hop.world.far",
            why: None,
            params: &[
                Param {
                    name: "at",
                    ty: &TY_VEC3,
                    has_default: false,
                },
            ],
            result: &TY_INT,
            triggers: &[],
            call: fn_far_7,
        },
    ],
    externs: &[
        Extern {
            library: "raylib",
            symbol: "ClearBackground",
            params: &[
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "BeginMode3D",
            params: &[
                Param {
                    name: "eye",
                    ty: &TY_VEC3,
                    has_default: false,
                },
                Param {
                    name: "target",
                    ty: &TY_VEC3,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "EndMode3D",
            params: &[],
        },
        Extern {
            library: "raylib",
            symbol: "BeginShaderMode",
            params: &[
                Param {
                    name: "time",
                    ty: &TY_INT,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "EndShaderMode",
            params: &[],
        },
        Extern {
            library: "raylib",
            symbol: "DrawCube",
            params: &[
                Param {
                    name: "box",
                    ty: &TY_BOX,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "DrawCubeWires",
            params: &[
                Param {
                    name: "box",
                    ty: &TY_BOX,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "DrawModelEx",
            params: &[
                Param {
                    name: "asset",
                    ty: &TY_ASSET,
                    has_default: false,
                },
                Param {
                    name: "at",
                    ty: &TY_VEC3,
                    has_default: false,
                },
                Param {
                    name: "yaw",
                    ty: &TY_RANGE_0_359,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "DrawText",
            params: &[
                Param {
                    name: "text",
                    ty: &TY_TEXT,
                    has_default: false,
                },
                Param {
                    name: "x",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "y",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "size",
                    ty: &TY_INT,
                    has_default: false,
                },
                Param {
                    name: "color",
                    ty: &TY_RGB,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "IsKeyDown",
            params: &[
                Param {
                    name: "key",
                    ty: &TY_INT,
                    has_default: false,
                },
            ],
        },
        Extern {
            library: "raylib",
            symbol: "CheckCollisionBoxes",
            params: &[
                Param {
                    name: "a",
                    ty: &TY_BOX,
                    has_default: false,
                },
                Param {
                    name: "b",
                    ty: &TY_BOX,
                    has_default: false,
                },
            ],
        },
    ],
    states: &[
        State {
            key: "stage",
            qualified: "hop.world.stage",
            ty: &TY_LEVEL,
        },
        State {
            key: "ticks",
            qualified: "hop.world.ticks",
            ty: &TY_INT,
        },
        State {
            key: "player",
            qualified: "hop.world.player",
            ty: &TY_PLAYER,
        },
        State {
            key: "taken",
            qualified: "hop.world.taken",
            ty: &TY_SET_INT,
        },
        State {
            key: "crawlers",
            qualified: "hop.world.crawlers",
            ty: &TY_MAP_INT_CRAWLER,
        },
        State {
            key: "lives",
            qualified: "hop.world.lives",
            ty: &TY_RANGE_0_3,
        },
        State {
            key: "mode",
            qualified: "hop.world.mode",
            ty: &TY_MODE,
        },
    ],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[],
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

/// `Rgb`.
pub static TY_RGB: Ty = Ty {
    name: "Rgb",
    wanted: "Rgb",
    shape: Shape::Record(
        &[("r", &TY_RANGE_0_255), ("g", &TY_RANGE_0_255), ("b", &TY_RANGE_0_255)],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Rgb>(d, |_| true),
};

/// `0..=255`.
pub static TY_RANGE_0_255: Ty = Ty {
    name: "0..=255",
    wanted: "0..=255",
    shape: Shape::Int,
    range: Some((0, 255)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_255(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `Vec3`.
pub static TY_VEC3: Ty = Ty {
    name: "Vec3",
    wanted: "Vec3",
    shape: Shape::Record(&[("x", &TY_SUB), ("y", &TY_SUB), ("z", &TY_SUB)]),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::geom::Vec3>(d, |_| true),
};

/// `Sub`.
pub static TY_SUB: Ty = Ty {
    name: "Sub",
    wanted: "-1048576..=1048576",
    shape: Shape::Int,
    range: Some((-1048576, 1048576)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::sub(v).unwrap_or(false)),
};

/// `Int`.
pub static TY_INT: Ty = Ty {
    name: "Int",
    wanted: "Int",
    shape: Shape::Int,
    range: None,
    admits: |d| rt::data::admits::<Int>(d, |_| true),
};

/// `Box`.
pub static TY_BOX: Ty = Ty {
    name: "Box",
    wanted: "Box",
    shape: Shape::Record(&[("lo", &TY_VEC3), ("hi", &TY_VEC3)]),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::geom::Box_>(d, |_| true),
};

/// `Asset`.
pub static TY_ASSET: Ty = Ty {
    name: "Asset",
    wanted: "PipMesh | CrawlerMesh | GemMesh | FlagMesh",
    shape: Shape::Sum(
        &[("PipMesh", &[]), ("CrawlerMesh", &[]), ("GemMesh", &[]), ("FlagMesh", &[])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::render::Asset>(d, |_| true),
};

/// `0..=359`.
pub static TY_RANGE_0_359: Ty = Ty {
    name: "0..=359",
    wanted: "0..=359",
    shape: Shape::Int,
    range: Some((0, 359)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_359(v).unwrap_or(false)),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `LevelNo`.
pub static TY_LEVEL_NO: Ty = Ty {
    name: "LevelNo",
    wanted: "1..=2",
    shape: Shape::Int,
    range: Some((1, 2)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::level_no(v).unwrap_or(false)),
};

/// `Pad`.
pub static TY_PAD: Ty = Ty {
    name: "Pad",
    wanted: "Pad",
    shape: Shape::Record(
        &[
            ("left", &TY_BOOL),
            ("right", &TY_BOOL),
            ("forward", &TY_BOOL),
            ("back", &TY_BOOL),
            ("jump", &TY_BOOL),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Pad>(d, |_| true),
};

/// `Bool`.
pub static TY_BOOL: Ty = Ty {
    name: "Bool",
    wanted: "Bool",
    shape: Shape::Bool,
    range: None,
    admits: |d| rt::data::admits::<bool>(d, |_| true),
};

/// `List[Text]`.
pub static TY_LIST_TEXT: Ty = Ty {
    name: "List[Text]",
    wanted: "List[Text]",
    shape: Shape::List(&TY_TEXT),
    range: None,
    admits: |d| rt::data::admits::<Vec<String>>(d, |_| true),
};

/// `Level`.
pub static TY_LEVEL: Ty = Ty {
    name: "Level",
    wanted: "Level",
    shape: Shape::Record(
        &[
            ("name", &TY_TEXT),
            ("start", &TY_VEC3),
            ("solids", &TY_LIST_SOLID),
            ("movers", &TY_LIST_MOVER),
            ("gems", &TY_LIST_GEM),
            ("crawlers", &TY_LIST_CRAWLER),
            ("goal", &TY_VEC3),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Level>(d, |_| true),
};

/// `List[Solid]`.
pub static TY_LIST_SOLID: Ty = Ty {
    name: "List[Solid]",
    wanted: "List[Solid]",
    shape: Shape::List(&TY_SOLID),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::hop::model::Solid>>(d, |_| true),
};

/// `Solid`.
pub static TY_SOLID: Ty = Ty {
    name: "Solid",
    wanted: "Solid",
    shape: Shape::Record(&[("box", &TY_BOX), ("color", &TY_RGB)]),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Solid>(d, |_| true),
};

/// `List[Mover]`.
pub static TY_LIST_MOVER: Ty = Ty {
    name: "List[Mover]",
    wanted: "List[Mover]",
    shape: Shape::List(&TY_MOVER),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::hop::model::Mover>>(d, |_| true),
};

/// `Mover`.
pub static TY_MOVER: Ty = Ty {
    name: "Mover",
    wanted: "Mover",
    shape: Shape::Record(
        &[
            ("no", &TY_INT),
            ("home", &TY_BOX),
            ("step", &TY_VEC3),
            ("span", &TY_RANGE_1_1024),
            ("color", &TY_RGB),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Mover>(d, |_| true),
};

/// `1..=1024`.
pub static TY_RANGE_1_1024: Ty = Ty {
    name: "1..=1024",
    wanted: "1..=1024",
    shape: Shape::Int,
    range: Some((1, 1024)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_1_1024(v).unwrap_or(false)),
};

/// `List[Gem]`.
pub static TY_LIST_GEM: Ty = Ty {
    name: "List[Gem]",
    wanted: "List[Gem]",
    shape: Shape::List(&TY_GEM),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::hop::model::Gem>>(d, |_| true),
};

/// `Gem`.
pub static TY_GEM: Ty = Ty {
    name: "Gem",
    wanted: "Gem",
    shape: Shape::Record(&[("no", &TY_INT), ("at", &TY_VEC3)]),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Gem>(d, |_| true),
};

/// `List[Crawler]`.
pub static TY_LIST_CRAWLER: Ty = Ty {
    name: "List[Crawler]",
    wanted: "List[Crawler]",
    shape: Shape::List(&TY_CRAWLER),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::hop::model::Crawler>>(d, |_| true),
};

/// `Crawler`.
pub static TY_CRAWLER: Ty = Ty {
    name: "Crawler",
    wanted: "Crawler",
    shape: Shape::Record(
        &[
            ("no", &TY_INT),
            ("at", &TY_VEC3),
            ("lo", &TY_SUB),
            ("hi", &TY_SUB),
            ("dir", &TY_RANGE_MINUS1_1),
            ("speed", &TY_RANGE_1_8),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Crawler>(d, |_| true),
};

/// `-1..=1`.
pub static TY_RANGE_MINUS1_1: Ty = Ty {
    name: "-1..=1",
    wanted: "-1..=1",
    shape: Shape::Int,
    range: Some((-1, 1)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_minus1_1(v).unwrap_or(false)),
};

/// `1..=8`.
pub static TY_RANGE_1_8: Ty = Ty {
    name: "1..=8",
    wanted: "1..=8",
    shape: Shape::Int,
    range: Some((1, 8)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_1_8(v).unwrap_or(false)),
};

/// `Player`.
pub static TY_PLAYER: Ty = Ty {
    name: "Player",
    wanted: "Player",
    shape: Shape::Record(
        &[
            ("at", &TY_VEC3),
            ("vel", &TY_VEC3),
            ("grounded", &TY_BOOL),
            ("coyote", &TY_RANGE_0_6),
            ("jump_held", &TY_BOOL),
            ("riding", &TY_OPTION_INT),
            ("yaw", &TY_RANGE_0_359),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Player>(d, |_| true),
};

/// `0..=6`.
pub static TY_RANGE_0_6: Ty = Ty {
    name: "0..=6",
    wanted: "0..=6",
    shape: Shape::Int,
    range: Some((0, 6)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_6(v).unwrap_or(false)),
};

/// `Option[Int]`.
pub static TY_OPTION_INT: Ty = Ty {
    name: "Option[Int]",
    wanted: "Option[Int]",
    shape: Shape::Option(&TY_INT),
    range: None,
    admits: |d| rt::data::admits::<Opt<Int>>(d, |_| true),
};

/// `Set[Int]`.
pub static TY_SET_INT: Ty = Ty {
    name: "Set[Int]",
    wanted: "Set[Int]",
    shape: Shape::Set(&TY_INT),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<Int>>(d, |_| true),
};

/// `Map[Int, Crawler]`.
pub static TY_MAP_INT_CRAWLER: Ty = Ty {
    name: "Map[Int, Crawler]",
    wanted: "Map[Int, Crawler]",
    shape: Shape::Map(&TY_INT, &TY_CRAWLER),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<Int, crate::hop::model::Crawler>,
    >(d, |_| true),
};

/// `0..=3`.
pub static TY_RANGE_0_3: Ty = Ty {
    name: "0..=3",
    wanted: "0..=3",
    shape: Shape::Int,
    range: Some((0, 3)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_3(v).unwrap_or(false)),
};

/// `Mode`.
pub static TY_MODE: Ty = Ty {
    name: "Mode",
    wanted: "Playing | Won | Lost",
    shape: Shape::Sum(&[("Playing", &[]), ("Won", &[]), ("Lost", &[])]),
    range: None,
    admits: |d| rt::data::admits::<crate::hop::model::Mode>(d, |_| true),
};
