//! Module `drone.air`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use crate::rt::float::Float;

/// Type `drone.air.Seed`, `drone/air.slg:5`.
/// Checked against `1..=2147483646` wherever a value of it is given.
pub type Seed = Int;

/// `left` periods until it turns; with a seed to a strength it draws, without one to `steady`
///
/// Record `drone.air.Air`, `drone/air.slg:12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Air {
    pub seed: Opt<Int>,
    pub steady: crate::drone::body::Wind,
    pub left: i64,
    pub toward: crate::drone::body::Wind,
    pub now: crate::drone::body::Wind,
}

impl Show for Air {
    fn show(&self) -> String {
        rt::show::record(
            "Air",
            &[
                ("seed", self.seed.show()),
                ("steady", self.steady.show()),
                ("left", Int::from(self.left).show()),
                ("toward", self.toward.show()),
                ("now", self.now.show()),
            ],
        )
    }
}

impl Air {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        seed: Option<Opt<Int>>,
        steady: Option<crate::drone::body::Wind>,
        left: Option<Int>,
        toward: Option<crate::drone::body::Wind>,
        now: Option<crate::drone::body::Wind>,
    ) -> R<Self> {
        let seed = seed.unwrap_or_default();
        rt::claim(crate::conform::option_seed(&seed)?, "field `seed`")?;
        let steady = match steady {
            Some(x) => x,
            None => crate::drone::body::Wind::new(None, None)?,
        };
        let left = left.unwrap_or_default();
        rt::claim(crate::conform::range_0_50(&left)?, "field `left`")?;
        let toward = match toward {
            Some(x) => x,
            None => crate::drone::body::Wind::new(None, None)?,
        };
        let now = match now {
            Some(x) => x,
            None => crate::drone::body::Wind::new(None, None)?,
        };
        Ok(Air {
            seed,
            steady,
            left: rt::word::fit::<i64>(left)?,
            toward,
            now,
        })
    }
}

/// Constant `drone.air.SECOND`, `drone/air.slg:7`.
pub const SECOND: Int = 50;

/// how much of the way to its next strength the wind goes in one period
///
/// Constant `drone.air.SHARE`, `drone/air.slg:9`.
pub const SHARE: Float = Float::new(0.1);

/// the minimal standard generator: Park and Miller, Communications of the ACM 31 (1988)
///
/// Fn `drone.air.drawn`, `drone/air.slg:21`.
pub fn drawn(s: Int) -> R<Int> {
    let result: Int = rt::int::modulo(s * 16807, 2147483647)?;
    rt::claim(crate::conform::seed(&result)?, "the result of drone.air.drawn")?;
    Ok(result)
}

/// a seed as a number from -1 to 1
///
/// Fn `drone.air.swing`, `drone/air.slg:24`.
pub fn swing(s: Int) -> R<Float> {
    rt::claim(crate::conform::seed(&s)?, "argument `s` of drone.air.swing")?;
    Ok(
        ((Float::new(2.0) * Float::ratio(s, 1)) / Float::new(2147483647.0))
            - Float::new(1.0),
    )
}

/// the air one period later
///
/// Fn `drone.air.blown`, `drone/air.slg:28`.
pub fn blown(a: &Air) -> R<Air> {
    let to: Air = if a.left > 0 { a.to_owned() } else { turned(a)? };
    let mut tmp1 = to.clone();
    let tmp2 = Int::from(to.left) - 1;
    rt::claim(crate::conform::range_0_50(&tmp2)?, "field `left`")?;
    tmp1.left = rt::word::fit::<i64>(tmp2)?;
    let tmp3 = crate::drone::body::Wind::new(
        Some(
            crate::units::FloatMPerS(
                a.now.along.0 + ((to.toward.along.0 - a.now.along.0) * SHARE),
            ),
        ),
        Some(
            crate::units::FloatMPerS(
                a.now.up.0 + ((to.toward.up.0 - a.now.up.0) * SHARE),
            ),
        ),
    )?;
    tmp1.now = tmp3;
    Ok(tmp1)
}

/// Fn `drone.air.turned`, `drone/air.slg:40`.
pub fn turned(a: &Air) -> R<Air> {
    Ok(
        match &a.seed {
            Opt::None => {
                let mut tmp1 = a.to_owned();
                let tmp2 = SECOND;
                rt::claim(crate::conform::range_0_50(&tmp2)?, "field `left`")?;
                tmp1.left = rt::word::fit::<i64>(tmp2)?;
                let tmp3 = a.steady.clone();
                tmp1.toward = tmp3;
                tmp1
            }
            Opt::Some(s) => {
                let along: Int = drawn(*s)?;
                let up: Int = drawn(along)?;
                let toward: crate::drone::body::Wind = crate::drone::body::Wind::new(
                    Some(crate::units::FloatMPerS((Float::new(6.0)) * swing(along)?)),
                    Some(crate::units::FloatMPerS((Float::new(2.0)) * swing(up)?)),
                )?;
                let mut tmp5 = a.to_owned();
                let tmp6 = Opt::Some(up);
                rt::claim(crate::conform::option_seed(&tmp6)?, "field `seed`")?;
                tmp5.seed = tmp6;
                let tmp7 = SECOND;
                rt::claim(crate::conform::range_0_50(&tmp7)?, "field `left`")?;
                tmp5.left = rt::word::fit::<i64>(tmp7)?;
                let tmp8 = toward;
                tmp5.toward = tmp8;
                tmp5
            }
        },
    )
}

/// the check that its authors give: from 1, the 10,000th number is 1043618065
///
/// Test `drone.air.as_published`, `drone/air.slg:50`.
pub fn as_published(_m: &mut Machine) -> R<()> {
    let mut s: Int = 1;
    rt::claim(crate::conform::seed(&s)?, "`s`")?;
    for _ in (Range {
        lo: 1,
        hi: 10000,
        inclusive: true,
    })
        .list()?
    {
        let tmp1 = drawn(s)?;
        rt::claim(crate::conform::seed(&tmp1)?, "a write to s")?;
        s = tmp1;
    }
    rt::assert(s == 1043618065)?;
    Ok(())
}
