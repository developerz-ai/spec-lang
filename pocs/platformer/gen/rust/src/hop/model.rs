//! Module `hop.model`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};

/// one frame of controls, sampled once per tick
///
/// Record `hop.model.Pad`, `hop/model.slg:7`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pad {
    pub left: bool,
    pub right: bool,
    pub forward: bool,
    pub back: bool,
    pub jump: bool,
}

impl Show for Pad {
    fn show(&self) -> String {
        rt::show::record(
            "Pad",
            &[
                ("left", self.left.show()),
                ("right", self.right.show()),
                ("forward", self.forward.show()),
                ("back", self.back.show()),
                ("jump", self.jump.show()),
            ],
        )
    }
}

impl Pad {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        left: Option<bool>,
        right: Option<bool>,
        forward: Option<bool>,
        back: Option<bool>,
        jump: Option<bool>,
    ) -> R<Self> {
        let left = left.unwrap_or_default();
        let right = right.unwrap_or_default();
        let forward = forward.unwrap_or_default();
        let back = back.unwrap_or_default();
        let jump = jump.unwrap_or_default();
        Ok(Pad {
            left,
            right,
            forward,
            back,
            jump,
        })
    }
}

/// Record `hop.model.Rgb`, `hop/model.slg:16`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rgb {
    pub r: i64,
    pub g: i64,
    pub b: i64,
}

impl Show for Rgb {
    fn show(&self) -> String {
        rt::show::record(
            "Rgb",
            &[
                ("r", Int::from(self.r).show()),
                ("g", Int::from(self.g).show()),
                ("b", Int::from(self.b).show()),
            ],
        )
    }
}

impl Rgb {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(r: Int, g: Int, b: Int) -> R<Self> {
        rt::claim(crate::conform::range_0_255(&r)?, "field `r`")?;
        rt::claim(crate::conform::range_0_255(&g)?, "field `g`")?;
        rt::claim(crate::conform::range_0_255(&b)?, "field `b`")?;
        Ok(Rgb {
            r: rt::word::fit::<i64>(r)?,
            g: rt::word::fit::<i64>(g)?,
            b: rt::word::fit::<i64>(b)?,
        })
    }
}

/// Record `hop.model.Solid`, `hop/model.slg:18`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Solid {
    pub r#box: crate::hop::geom::Box_,
    pub color: Rgb,
}

impl Show for Solid {
    fn show(&self) -> String {
        rt::show::record(
            "Solid",
            &[("box", self.r#box.show()), ("color", self.color.show())],
        )
    }
}

/// a one-way platform: it carries whoever lands on it from above and never blocks from the side or below
///
/// Record `hop.model.Mover`, `hop/model.slg:20`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mover {
    pub no: Int,
    pub home: crate::hop::geom::Box_,
    pub step: crate::hop::geom::Vec3,
    pub span: i64,
    pub color: Rgb,
}

impl Show for Mover {
    fn show(&self) -> String {
        rt::show::record(
            "Mover",
            &[
                ("no", self.no.show()),
                ("home", self.home.show()),
                ("step", self.step.show()),
                ("span", Int::from(self.span).show()),
                ("color", self.color.show()),
            ],
        )
    }
}

impl Mover {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        no: Int,
        home: crate::hop::geom::Box_,
        step: crate::hop::geom::Vec3,
        span: Int,
        color: Rgb,
    ) -> R<Self> {
        rt::claim(crate::conform::range_1_1024(&span)?, "field `span`")?;
        Ok(Mover {
            no,
            home,
            step,
            span: rt::word::fit::<i64>(span)?,
            color,
        })
    }
}

/// Record `hop.model.Gem`, `hop/model.slg:23`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Gem {
    pub no: Int,
    pub at: crate::hop::geom::Vec3,
}

impl Show for Gem {
    fn show(&self) -> String {
        rt::show::record("Gem", &[("no", self.no.show()), ("at", self.at.show())])
    }
}

/// a crawler patrols along x between lo and hi
///
/// Record `hop.model.Crawler`, `hop/model.slg:25`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Crawler {
    pub no: Int,
    pub at: crate::hop::geom::Vec3,
    pub lo: i64,
    pub hi: i64,
    pub dir: i64,
    pub speed: i64,
}

impl Show for Crawler {
    fn show(&self) -> String {
        rt::show::record(
            "Crawler",
            &[
                ("no", self.no.show()),
                ("at", self.at.show()),
                ("lo", Int::from(self.lo).show()),
                ("hi", Int::from(self.hi).show()),
                ("dir", Int::from(self.dir).show()),
                ("speed", Int::from(self.speed).show()),
            ],
        )
    }
}

impl Crawler {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        no: Int,
        at: crate::hop::geom::Vec3,
        lo: Int,
        hi: Int,
        dir: Int,
        speed: Int,
    ) -> R<Self> {
        rt::claim(crate::conform::sub(&lo)?, "field `lo`")?;
        rt::claim(crate::conform::sub(&hi)?, "field `hi`")?;
        rt::claim(crate::conform::range_minus1_1(&dir)?, "field `dir`")?;
        rt::claim(crate::conform::range_1_8(&speed)?, "field `speed`")?;
        Ok(Crawler {
            no,
            at,
            lo: rt::word::fit::<i64>(lo)?,
            hi: rt::word::fit::<i64>(hi)?,
            dir: rt::word::fit::<i64>(dir)?,
            speed: rt::word::fit::<i64>(speed)?,
        })
    }
}

/// Record `hop.model.Level`, `hop/model.slg:28`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level {
    pub name: String,
    pub start: crate::hop::geom::Vec3,
    pub solids: Vec<Solid>,
    pub movers: Vec<Mover>,
    pub gems: Vec<Gem>,
    pub crawlers: Vec<Crawler>,
    pub goal: crate::hop::geom::Vec3,
}

impl Show for Level {
    fn show(&self) -> String {
        rt::show::record(
            "Level",
            &[
                ("name", self.name.show()),
                ("start", self.start.show()),
                ("solids", self.solids.show()),
                ("movers", self.movers.show()),
                ("gems", self.gems.show()),
                ("crawlers", self.crawlers.show()),
                ("goal", self.goal.show()),
            ],
        )
    }
}

impl Level {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        name: String,
        start: crate::hop::geom::Vec3,
        solids: Vec<Solid>,
        movers: Option<Vec<Mover>>,
        gems: Option<Vec<Gem>>,
        crawlers: Option<Vec<Crawler>>,
        goal: crate::hop::geom::Vec3,
    ) -> R<Self> {
        let movers = movers.unwrap_or_default();
        let gems = gems.unwrap_or_default();
        let crawlers = crawlers.unwrap_or_default();
        Ok(Level {
            name,
            start,
            solids,
            movers,
            gems,
            crawlers,
            goal,
        })
    }
}

/// Sum `hop.model.Mode`, `hop/model.slg:38`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Playing,
    Won,
    Lost,
}

impl Show for Mode {
    fn show(&self) -> String {
        match self {
            Mode::Playing => "Playing".to_string(),
            Mode::Won => "Won".to_string(),
            Mode::Lost => "Lost".to_string(),
        }
    }
}

/// riding names the mover the feet are on, so the body moves with it
///
/// Record `hop.model.Player`, `hop/model.slg:40`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Player {
    pub at: crate::hop::geom::Vec3,
    pub vel: crate::hop::geom::Vec3,
    pub grounded: bool,
    pub coyote: i64,
    pub jump_held: bool,
    pub riding: Opt<Int>,
    pub yaw: i64,
}

impl Show for Player {
    fn show(&self) -> String {
        rt::show::record(
            "Player",
            &[
                ("at", self.at.show()),
                ("vel", self.vel.show()),
                ("grounded", self.grounded.show()),
                ("coyote", Int::from(self.coyote).show()),
                ("jump_held", self.jump_held.show()),
                ("riding", self.riding.show()),
                ("yaw", Int::from(self.yaw).show()),
            ],
        )
    }
}

impl Player {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        at: crate::hop::geom::Vec3,
        vel: Option<crate::hop::geom::Vec3>,
        grounded: Option<bool>,
        coyote: Option<Int>,
        jump_held: Option<bool>,
        riding: Option<Opt<Int>>,
        yaw: Option<Int>,
    ) -> R<Self> {
        let vel = match vel {
            Some(x) => x,
            None => crate::hop::geom::Vec3::new(0, 0, 0)?,
        };
        let grounded = grounded.unwrap_or_default();
        let coyote = coyote.unwrap_or_default();
        rt::claim(crate::conform::range_0_6(&coyote)?, "field `coyote`")?;
        let jump_held = jump_held.unwrap_or_default();
        let riding = riding.unwrap_or_default();
        let yaw = yaw.unwrap_or_default();
        rt::claim(crate::conform::range_0_359(&yaw)?, "field `yaw`")?;
        Ok(Player {
            at,
            vel,
            grounded,
            coyote: rt::word::fit::<i64>(coyote)?,
            jump_held,
            riding,
            yaw: rt::word::fit::<i64>(yaw)?,
        })
    }
}
