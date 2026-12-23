//! Module `drone.body`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Fun, Int, R, Show};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::interval::Interval;
use crate::rt::time::Time;

/// what a motor can give: nothing backwards, and no more than this
///
/// Type `drone.body.Push`, `drone/body.slg:22`.
/// Checked against `Float[m*kg/s^2](0.0..=5.0)` wherever a value of it is given.
pub type Push = crate::units::FloatMKgPerS2;

/// Record `drone.body.Motors`, `drone/body.slg:27`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Motors {
    pub front: crate::units::FloatMKgPerS2,
    pub rear: crate::units::FloatMKgPerS2,
}

impl Show for Motors {
    fn show(&self) -> String {
        rt::show::record(
            "Motors",
            &[("front", self.front.show()), ("rear", self.rear.show())],
        )
    }
}

impl Motors {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        front: crate::units::FloatMKgPerS2,
        rear: crate::units::FloatMKgPerS2,
    ) -> R<Self> {
        rt::claim(crate::conform::push(&front)?, "field `front`")?;
        rt::claim(crate::conform::push(&rear)?, "field `rear`")?;
        Ok(Motors { front, rear })
    }
}

/// what the air does: along the ground, and upwards
///
/// Record `drone.body.Wind`, `drone/body.slg:32`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wind {
    pub along: crate::units::FloatMPerS,
    pub up: crate::units::FloatMPerS,
}

impl Show for Wind {
    fn show(&self) -> String {
        rt::show::record("Wind", &[("along", self.along.show()), ("up", self.up.show())])
    }
}

impl Wind {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        along: Option<crate::units::FloatMPerS>,
        up: Option<crate::units::FloatMPerS>,
    ) -> R<Self> {
        let along = match along {
            Some(x) => x,
            None => crate::units::FloatMPerS(Float::new(0.0)),
        };
        rt::claim(crate::conform::float_with_unit_range(&along)?, "field `along`")?;
        let up = match up {
            Some(x) => x,
            None => crate::units::FloatMPerS(Float::new(0.0)),
        };
        rt::claim(crate::conform::float_with_unit_range_2(&up)?, "field `up`")?;
        Ok(Wind { along, up })
    }
}

/// Record `drone.body.Body`, `drone/body.slg:35`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Body {
    pub x: crate::units::FloatM,
    pub z: crate::units::FloatM,
    pub lean: crate::units::FloatRad,
    pub vx: crate::units::FloatMPerS,
    pub vz: crate::units::FloatMPerS,
    pub turn: crate::units::FloatRadPerS,
    pub push: Motors,
}

impl Show for Body {
    fn show(&self) -> String {
        rt::show::record(
            "Body",
            &[
                ("x", self.x.show()),
                ("z", self.z.show()),
                ("lean", self.lean.show()),
                ("vx", self.vx.show()),
                ("vz", self.vz.show()),
                ("turn", self.turn.show()),
                ("push", self.push.show()),
            ],
        )
    }
}

impl Body {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        x: Option<crate::units::FloatM>,
        z: crate::units::FloatM,
        lean: Option<crate::units::FloatRad>,
        vx: Option<crate::units::FloatMPerS>,
        vz: Option<crate::units::FloatMPerS>,
        turn: Option<crate::units::FloatRadPerS>,
        push: Option<Motors>,
    ) -> R<Self> {
        let x = match x {
            Some(x) => x,
            None => crate::units::FloatM(Float::new(0.0)),
        };
        let lean = match lean {
            Some(x) => x,
            None => crate::units::FloatRad(Float::new(0.0)),
        };
        let vx = match vx {
            Some(x) => x,
            None => crate::units::FloatMPerS(Float::new(0.0)),
        };
        let vz = match vz {
            Some(x) => x,
            None => crate::units::FloatMPerS(Float::new(0.0)),
        };
        let turn = match turn {
            Some(x) => x,
            None => crate::units::FloatRadPerS(Float::new(0.0)),
        };
        let push = match push {
            Some(x) => x,
            None => hover()?.to_owned(),
        };
        Ok(Body {
            x,
            z,
            lean,
            vx,
            vz,
            turn,
            push,
        })
    }
}

/// Record `drone.body.Slope`, `drone/body.slg:45`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slope {
    pub vx: crate::units::FloatMPerS,
    pub vz: crate::units::FloatMPerS,
    pub turn: crate::units::FloatRadPerS,
    pub ax: crate::units::FloatMPerS2,
    pub az: crate::units::FloatMPerS2,
    pub spin: crate::units::FloatRadPerS2,
    pub front: crate::units::FloatMKgPerS3,
    pub rear: crate::units::FloatMKgPerS3,
}

impl Show for Slope {
    fn show(&self) -> String {
        rt::show::record(
            "Slope",
            &[
                ("vx", self.vx.show()),
                ("vz", self.vz.show()),
                ("turn", self.turn.show()),
                ("ax", self.ax.show()),
                ("az", self.az.show()),
                ("spin", self.spin.show()),
                ("front", self.front.show()),
                ("rear", self.rear.show()),
            ],
        )
    }
}

/// Constant `drone.body.GRAVITY`, `drone/body.slg:8`.
pub const GRAVITY: crate::units::FloatMPerS2 = crate::units::FloatMPerS2(
    Float::new(9.81),
);

/// Constant `drone.body.MASS`, `drone/body.slg:9`.
pub const MASS: crate::units::FloatKg = crate::units::FloatKg(Float::new(0.5));

/// from the middle to each motor
///
/// Constant `drone.body.ARM`, `drone/body.slg:11`.
pub const ARM: crate::units::FloatM = crate::units::FloatM(Float::new(0.12));

/// Constant `drone.body.INERTIA`, `drone/body.slg:14`.
pub const INERTIA: crate::units::FloatM2Kg = crate::units::FloatM2Kg(Float::new(0.004));

/// a motor has made 63% of a change after this time
///
/// Constant `drone.body.LAG`, `drone/body.slg:16`.
pub const LAG: Time = Time(40000000);

/// what the air pulls for each metre a second between it and the machine
///
/// Constant `drone.body.DRAG`, `drone/body.slg:19`.
pub const DRAG: crate::units::FloatKgPerS = crate::units::FloatKgPerS(Float::new(0.2));

/// Constant `drone.body.MOST`, `drone/body.slg:25`.
pub const MOST: crate::units::FloatMKgPerS2 = crate::units::FloatMKgPerS2(
    Float::new(5.0),
);

/// half of the weight on each motor
///
/// Constant `drone.body.HOVER`, `drone/body.slg:29`.
pub fn hover() -> R<&'static Motors> {
    static KEPT: std::sync::OnceLock<Motors> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Motors::new(
                crate::units::FloatMKgPerS2(Float::new(2.4525)),
                crate::units::FloatMKgPerS2(Float::new(2.4525)),
            )
        },
    )
}

/// how fast each part of `b` changes, with the motors asked for `ask`
///
/// Fn `drone.body.slope`, `drone/body.slg:56`.
pub fn slope(
    b: &Body,
    ask: &Motors,
    wind: Option<Wind>,
    drag: Option<crate::units::FloatKgPerS>,
) -> R<Slope> {
    let wind = match wind {
        Some(x) => x,
        None => Wind::new(None, None)?,
    };
    let drag = drag.unwrap_or(DRAG);
    let lift: crate::units::FloatMPerS2 = crate::units::FloatMPerS2(
        (b.push.front.0 + b.push.rear.0) / MASS.0,
    );
    Ok(Slope {
        vx: b.vx,
        vz: b.vz,
        turn: b.turn,
        ax: crate::units::FloatMPerS2(
            (lift.0 * crate::science::sin(b.lean)?)
                - (((b.vx.0 - wind.along.0) * drag.0) / MASS.0),
        ),
        az: crate::units::FloatMPerS2(
            ((lift.0 * crate::science::cos(b.lean)?)
                - (((b.vz.0 - wind.up.0) * drag.0) / MASS.0)) - GRAVITY.0,
        ),
        spin: crate::units::FloatRadPerS2(
            (((b.push.rear.0 - b.push.front.0) * ARM.0) / INERTIA.0) * (Float::new(1.0)),
        ),
        front: crate::units::FloatMKgPerS3(
            (ask.front.0 - b.push.front.0) / (Float::ratio(LAG.0, 1000000000)),
        ),
        rear: crate::units::FloatMKgPerS3(
            (ask.rear.0 - b.push.rear.0) / (Float::ratio(LAG.0, 1000000000)),
        ),
    })
}

/// `b` a time `dt` further along a slope
///
/// Fn `drone.body.along`, `drone/body.slg:71`.
pub fn along(b: &Body, d: &Slope, dt: crate::units::FloatS) -> R<Body> {
    Body::new(
        Some(crate::units::FloatM(b.x.0 + (d.vx.0 * dt.0))),
        crate::units::FloatM(b.z.0 + (d.vz.0 * dt.0)),
        Some(crate::units::FloatRad(b.lean.0 + (d.turn.0 * dt.0))),
        Some(crate::units::FloatMPerS(b.vx.0 + (d.ax.0 * dt.0))),
        Some(crate::units::FloatMPerS(b.vz.0 + (d.az.0 * dt.0))),
        Some(crate::units::FloatRadPerS(b.turn.0 + (d.spin.0 * dt.0))),
        Some(
            Motors::new(
                crate::units::FloatMKgPerS2(b.push.front.0 + (d.front.0 * dt.0)),
                crate::units::FloatMKgPerS2(b.push.rear.0 + (d.rear.0 * dt.0)),
            )?,
        ),
    )
}

/// Fn `drone.body.left_alone`, `drone/body.slg:82`.
pub fn left_alone(
    m: &mut Machine,
    b: &Body,
    drag: crate::units::FloatKgPerS,
    span: Time,
) -> R<Body> {
    Ok(
        match rt::handled(
            rt::catch(|| Ok(
                rt::list::last(
                        &crate::science::solve_body(
                            m,
                            b,
                            &{
                                let b = b.to_owned();
                                Fun::new(move |
                                    m: &mut crate::machine::Machine,
                                    (s, dt): (Body, Time),
                                | -> R<Body> {
                                    crate::science::rk4_body_slope(
                                        m,
                                        &s,
                                        &{
                                            let b = b.clone();
                                            Fun::new(move |
                                                _m: &mut crate::machine::Machine,
                                                (a,): (Body,),
                                            | -> R<Slope> { slope(&a, &b.push, None, Some(drag)) })
                                        },
                                        &Fun::new(move |
                                            _m: &mut crate::machine::Machine,
                                            (a, d, t): (Body, Slope, crate::units::FloatS),
                                        | -> R<Body> { along(&a, &d, t) }),
                                        dt,
                                    )
                                })
                            },
                            Time(20000000),
                            span,
                        )?,
                    )?
                    .to_owned(),
            )),
        )? {
            Some(x) => x,
            None => b.to_owned(),
        },
    )
}

/// Test `drone.body.falls_against_the_air`, `drone/body.slg:120`.
pub fn falls_against_the_air(
    m: &mut Machine,
    t: Time,
    vz: crate::units::FloatMPerS,
) -> R<()> {
    rt::digest::value("t", &t);
    rt::digest::value("vz", &vz);
    let off: Motors = Motors::new(
        crate::units::FloatMKgPerS2(Float::new(0.0)),
        crate::units::FloatMKgPerS2(Float::new(0.0)),
    )?;
    let tmp1 = {
        let tmp_by1: crate::units::FloatMPerS = crate::units::FloatMPerS(
            (vz.0.abs()) * Float::new(1e-7),
        );
        Interval {
            lo: crate::units::FloatMPerS(vz.0 - tmp_by1.0),
            hi: crate::units::FloatMPerS(vz.0 + tmp_by1.0),
            inclusive: true,
        }
    };
    rt::assert(
        tmp1
            .has(
                &left_alone(
                        m,
                        &Body::new(
                            None,
                            crate::units::FloatM(Float::new(100.0)),
                            None,
                            None,
                            None,
                            None,
                            Some(off.clone()),
                        )?,
                        DRAG,
                        t,
                    )?
                    .vz,
            ),
    )?;
    Ok(())
}

/// without air and with steady motors its path is a parabola, tilted by its lean
///
/// Law `drone.body.a_parabola`, `drone/body.slg:94`.
pub fn a_parabola(
    m: &mut Machine,
    lean: crate::units::FloatRad,
    push: crate::units::FloatMKgPerS2,
    vx: crate::units::FloatMPerS,
    vz: crate::units::FloatMPerS,
    n: Int,
) -> R<bool> {
    Ok({
        let t: Time = Time(rt::int::mul(n, 20000000)?);
        let from: Body = Body::new(
            None,
            crate::units::FloatM(Float::new(50.0)),
            Some(lean),
            Some(vx),
            Some(vz),
            None,
            Some(Motors::new(push, push)?),
        )?;
        let end: Body = left_alone(
            m,
            &from,
            crate::units::FloatKgPerS(Float::new(0.0)),
            t,
        )?;
        let lift: crate::units::FloatMPerS2 = crate::units::FloatMPerS2(
            (Float::new(2.0) * push.0) / MASS.0,
        );
        let x: crate::units::FloatM = crate::units::FloatM(
            (vx.0 * (Float::ratio(t.0, 1000000000)))
                + ((((lift.0 * crate::science::sin(lean)?)
                    * (Float::ratio(t.0, 1000000000))) * (Float::ratio(t.0, 1000000000)))
                    / Float::new(2.0)),
        );
        let z: crate::units::FloatM = crate::units::FloatM(
            ((Float::new(50.0)) + (vz.0 * (Float::ratio(t.0, 1000000000))))
                + (((((lift.0 * crate::science::cos(lean)?) - GRAVITY.0)
                    * (Float::ratio(t.0, 1000000000))) * (Float::ratio(t.0, 1000000000)))
                    / Float::new(2.0)),
        );
        (crate::units::FloatM(
            x.0 - (Float::new(1e-9)),
        )..=crate::units::FloatM(x.0 + (Float::new(1e-9))))
            .contains(&end.x)
            && (crate::units::FloatM(
                z.0 - (Float::new(1e-9)),
            )..=crate::units::FloatM(z.0 + (Float::new(1e-9))))
                .contains(&end.z) && end.lean == lean
    })
}

/// one motor stronger than the other turns it ever faster: its lean grows with the square of the time
///
/// Law `drone.body.a_steady_twist`, `drone/body.slg:111`.
pub fn a_steady_twist(
    m: &mut Machine,
    front: crate::units::FloatMKgPerS2,
    rear: crate::units::FloatMKgPerS2,
    n: Int,
) -> R<bool> {
    Ok({
        let t: Time = Time(rt::int::mul(n, 20000000)?);
        let end: Body = left_alone(
            m,
            &Body::new(
                None,
                crate::units::FloatM(Float::new(50.0)),
                None,
                None,
                None,
                None,
                Some(Motors::new(front, rear)?),
            )?,
            DRAG,
            t,
        )?;
        let lean: crate::units::FloatRad = crate::units::FloatRad(
            ((((((rear.0 - front.0) * ARM.0) / INERTIA.0) * (Float::new(1.0)))
                * (Float::ratio(t.0, 1000000000))) * (Float::ratio(t.0, 1000000000)))
                / Float::new(2.0),
        );
        (crate::units::FloatRad(
            lean.0 - (Float::new(1e-9)),
        )..=crate::units::FloatRad(lean.0 + (Float::new(1e-9))))
            .contains(&end.lean)
    })
}
