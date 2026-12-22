//! Module `hop.render`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// each mesh is one model file the game loads at start
///
/// Sum `hop.render.Asset`, `hop/render.slg:12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asset {
    PipMesh,
    CrawlerMesh,
    GemMesh,
    FlagMesh,
}

impl Show for Asset {
    fn show(&self) -> String {
        match self {
            Asset::PipMesh => "PipMesh".to_string(),
            Asset::CrawlerMesh => "CrawlerMesh".to_string(),
            Asset::GemMesh => "GemMesh".to_string(),
            Asset::FlagMesh => "FlagMesh".to_string(),
        }
    }
}

/// Sum `hop.render.Draw`, `hop/render.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Draw {
    Cube { r#box: crate::hop::geom::Box_, color: crate::hop::model::Rgb },
    Wires { r#box: crate::hop::geom::Box_, color: crate::hop::model::Rgb },
    Mesh { asset: Asset, at: crate::hop::geom::Vec3, yaw: Int },
}

impl Show for Draw {
    fn show(&self) -> String {
        match self {
            Draw::Cube { r#box, color } => {
                rt::show::record(
                    "Cube",
                    &[("box", r#box.show()), ("color", color.show())],
                )
            }
            Draw::Wires { r#box, color } => {
                rt::show::record(
                    "Wires",
                    &[("box", r#box.show()), ("color", color.show())],
                )
            }
            Draw::Mesh { asset, at, yaw } => {
                rt::show::record(
                    "Mesh",
                    &[("asset", asset.show()), ("at", at.show()), ("yaw", yaw.show())],
                )
            }
        }
    }
}

impl Draw {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_mesh(asset: Asset, at: crate::hop::geom::Vec3, yaw: Int) -> R<Self> {
        rt::claim(crate::conform::range_0_359(&yaw)?, "field `yaw`")?;
        Ok(Draw::Mesh { asset, at, yaw })
    }
}

/// Record `hop.render.Label`, `hop/render.slg:20`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Label {
    pub x: Int,
    pub y: Int,
    pub size: Int,
    pub text: String,
    pub color: crate::hop::model::Rgb,
}

impl Show for Label {
    fn show(&self) -> String {
        rt::show::record(
            "Label",
            &[
                ("x", self.x.show()),
                ("y", self.y.show()),
                ("size", self.size.show()),
                ("text", self.text.show()),
                ("color", self.color.show()),
            ],
        )
    }
}

/// time is the tick count, an exact integer; the shader divides it into seconds
///
/// Record `hop.render.Frame`, `hop/render.slg:22`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frame {
    pub sky: crate::hop::model::Rgb,
    pub eye: crate::hop::geom::Vec3,
    pub target: crate::hop::geom::Vec3,
    pub time: Int,
    pub world: Vec<Draw>,
    pub labels: Vec<Label>,
}

impl Show for Frame {
    fn show(&self) -> String {
        rt::show::record(
            "Frame",
            &[
                ("sky", self.sky.show()),
                ("eye", self.eye.show()),
                ("target", self.target.show()),
                ("time", self.time.show()),
                ("world", self.world.show()),
                ("labels", self.labels.show()),
            ],
        )
    }
}

/// Constant `hop.render.sky`, `hop/render.slg:32`.
pub fn sky() -> R<&'static crate::hop::model::Rgb> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Rgb> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::model::Rgb::new(135, 206, 235) })
}

/// Constant `hop.render.edge`, `hop/render.slg:33`.
pub fn edge() -> R<&'static crate::hop::model::Rgb> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Rgb> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::model::Rgb::new(30, 40, 30) })
}

/// Constant `hop.render.ink`, `hop/render.slg:34`.
pub fn ink() -> R<&'static crate::hop::model::Rgb> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Rgb> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::model::Rgb::new(255, 255, 255) })
}

/// the camera looks at the hero from the side and a little above, at a fixed distance
///
/// Constant `hop.render.eye_offset`, `hop/render.slg:36`.
pub fn eye_offset() -> R<&'static crate::hop::geom::Vec3> {
    static KEPT: std::sync::OnceLock<crate::hop::geom::Vec3> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::geom::Vec3::new(0, 512, 2048) })
}

/// Constant `hop.render.look_height`, `hop/render.slg:39`.
pub const LOOK_HEIGHT: Int = 192;

/// Fn `hop.render.asset_name`, `hop/render.slg:41`.
pub fn asset_name(a: &Asset) -> R<String> {
    Ok(
        match a {
            Asset::PipMesh => String::from("pip"),
            Asset::CrawlerMesh => String::from("crawler"),
            Asset::GemMesh => String::from("gem"),
            Asset::FlagMesh => String::from("flag"),
        },
    )
}

/// a gem bobs a quarter of a metre and turns three degrees a tick
///
/// Fn `hop.render.bob`, `hop/render.slg:49`.
pub fn bob(t: Int) -> R<Int> {
    rt::int::sub(rt::int::mul(crate::hop::geom::triangle(t, 32)?, 2)?, 32)
}

/// Fn `hop.render.block`, `hop/render.slg:53`.
pub fn block(
    r#box: &crate::hop::geom::Box_,
    color: &crate::hop::model::Rgb,
) -> R<Vec<Draw>> {
    Ok(
        vec![
            Draw::Cube {
                r#box: r#box.to_owned(),
                color: color.to_owned(),
            },
            Draw::Wires {
                r#box: r#box.to_owned(),
                color: edge()?.to_owned(),
            },
        ],
    )
}

/// Fn `hop.render.banner`, `hop/render.slg:55`.
pub fn banner(m_: &crate::hop::model::Mode) -> R<Vec<Label>> {
    Ok(
        match m_ {
            crate::hop::model::Mode::Playing => Vec::<Label>::new(),
            crate::hop::model::Mode::Won => {
                vec![
                    Label {
                        x: 380,
                        y: 250,
                        size: 40,
                        text: String::from("level clear"),
                        color: ink()?.to_owned(),
                    },
                ]
            }
            crate::hop::model::Mode::Lost => {
                vec![
                    Label {
                        x: 400,
                        y: 250,
                        size: 40,
                        text: String::from("game over"),
                        color: ink()?.to_owned(),
                    },
                ]
            }
        },
    )
}

/// solids, then movers, gems, crawlers, the flag and last the hero, so the order of the frame is fixed
///
/// Fn `hop.render.scene`, `hop/render.slg:61`.
pub fn scene(v: &crate::hop::world::View) -> R<Frame> {
    let target: crate::hop::geom::Vec3 = crate::hop::geom::plus(
        &v.player.at,
        &crate::hop::geom::Vec3::new(0, LOOK_HEIGHT, 0)?,
    )?;
    let mut draws: Vec<Draw> = Vec::<Draw>::new();
    for s in &v.stage.solids {
        draws = rt::list::concat(&draws, &block(&s.r#box, &s.color)?);
    }
    for m_ in &v.stage.movers {
        draws = rt::list::concat(
            &draws,
            &block(&crate::hop::physics::mover_box(m_, v.ticks)?, &m_.color)?,
        );
    }
    for g in rt::list::filter(
        &v.stage.gems,
        |g: &crate::hop::model::Gem| -> R<bool> { Ok(!v.taken.contains(&g.no)) },
    )? {
        let mut tmp1 = g.at.clone();
        let tmp2 = rt::int::add(g.at.y, bob(v.ticks)?)?;
        rt::claim(crate::conform::sub(&tmp2)?, "field `y`")?;
        tmp1.y = tmp2;
        let tmp3 = Draw::new_mesh(
            Asset::GemMesh,
            tmp1,
            rt::int::modulo(rt::int::mul(v.ticks, 3)?, 360)?,
        )?;
        draws.push(tmp3);
    }
    for c in &v.crawlers {
        let tmp4 = Draw::new_mesh(
            Asset::CrawlerMesh,
            c.at.clone(),
            if c.dir < 0 { 180 } else { 0 },
        )?;
        draws.push(tmp4);
    }
    let tmp5 = Draw::new_mesh(Asset::FlagMesh, v.stage.goal.clone(), 0)?;
    draws.push(tmp5);
    let tmp6 = Draw::new_mesh(Asset::PipMesh, v.player.at.clone(), v.player.yaw)?;
    draws.push(tmp6);
    let hud: Vec<Label> = vec![
        Label {
            x: 16,
            y: 12,
            size: 20,
            text: format!(
                "gems {}/{}",
                rt::int::count(v.taken.len()).show(),
                rt::int::count(v.stage.gems.len()).show(),
            ),
            color: ink()?.to_owned(),
        },
        Label {
            x: 16,
            y: 38,
            size: 20,
            text: format!("lives {}", v.lives.show()),
            color: ink()?.to_owned(),
        },
    ];
    Ok(Frame {
        sky: sky()?.to_owned(),
        eye: crate::hop::geom::plus(&target, eye_offset()?)?,
        target: target.clone(),
        time: v.ticks,
        world: draws.clone(),
        labels: rt::list::concat(&hud, &banner(&v.mode)?),
    })
}

/// Fn `hop.render.rgb_text`, `hop/render.slg:91`.
pub fn rgb_text(c: &crate::hop::model::Rgb) -> R<String> {
    Ok(format!("{},{},{}", c.r.show(), c.g.show(), c.b.show()))
}

/// Fn `hop.render.draw_text`, `hop/render.slg:93`.
pub fn draw_text(d: &Draw) -> R<String> {
    Ok(
        match d {
            Draw::Cube { r#box: tmp1, color: tmp2, .. } => {
                let b = (*tmp1).clone();
                let color = (*tmp2).clone();
                format!(
                    "cube {} {} {}",
                    crate::hop::geom::vec_text(&b.lo)?,
                    crate::hop::geom::vec_text(&b.hi)?,
                    rgb_text(&color)?,
                )
            }
            Draw::Wires { r#box: tmp3, color: tmp4, .. } => {
                let b = (*tmp3).clone();
                let color = (*tmp4).clone();
                format!(
                    "wires {} {} {}",
                    crate::hop::geom::vec_text(&b.lo)?,
                    crate::hop::geom::vec_text(&b.hi)?,
                    rgb_text(&color)?,
                )
            }
            Draw::Mesh { asset: tmp5, at: tmp6, yaw: tmp7, .. } => {
                let asset = (*tmp5).clone();
                let at = (*tmp6).clone();
                let yaw = *tmp7;
                format!(
                    "mesh {} {} {}",
                    asset_name(&asset)?,
                    crate::hop::geom::vec_text(&at)?,
                    yaw.show(),
                )
            }
        },
    )
}

/// a frame as text, one line per call the screen will make, so four backends can be compared without a GPU
///
/// Fn `hop.render.frame_lines`, `hop/render.slg:104`.
pub fn frame_lines(f: &Frame) -> R<Vec<String>> {
    Ok(
        rt::list::concat(
            &rt::list::concat(
                &[
                    format!("sky {}", rgb_text(&f.sky)?),
                    format!(
                        "camera {} {}",
                        crate::hop::geom::vec_text(&f.eye)?,
                        crate::hop::geom::vec_text(&f.target)?,
                    ),
                    format!("time {}", f.time.show()),
                ],
                &rt::list::map(&f.world, |d: &Draw| -> R<String> { draw_text(d) })?,
            ),
            &rt::list::map(
                &f.labels,
                |l: &Label| -> R<String> {
                    Ok(
                        format!(
                            "label {} {} {} {} {}",
                            l.x.show(),
                            l.y.show(),
                            l.size.show(),
                            rgb_text(&l.color)?,
                            l.text,
                        ),
                    )
                },
            )?,
        ),
    )
}

/// Fn `hop.render.dump`, `hop/render.slg:114`.
pub fn dump(m: &mut Machine) -> R<Vec<String>> {
    frame_lines(&scene(&crate::hop::world::view(m)?)?)
}
