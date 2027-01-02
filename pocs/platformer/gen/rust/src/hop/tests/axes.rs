//! Module `hop.tests.axes`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R};
use crate::machine::Machine;

/// Constant `hop.tests.axes.grey`, `hop/tests/axes.slg:14`.
pub fn grey() -> R<&'static crate::hop::model::Rgb> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Rgb> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::model::Rgb::new(1, 1, 1) })
}

/// Fn `hop.tests.axes.upright`, `hop/tests/axes.slg:31`.
pub fn upright(near: Int, far: Int) -> R<crate::hop::model::Solid> {
    Ok(crate::hop::model::Solid {
        r#box: crate::hop::geom::Box_ {
            lo: crate::hop::geom::Vec3::new(near, 0, -500)?,
            hi: crate::hop::geom::Vec3::new(far, 200, 500)?,
        },
        color: grey()?.to_owned(),
    })
}

/// Fn `hop.tests.axes.turned`, `hop/tests/axes.slg:34`.
pub fn turned(s: &crate::hop::model::Solid) -> R<crate::hop::model::Solid> {
    let b: crate::hop::geom::Box_ = s.r#box.clone();
    let mut tmp1 = s.to_owned();
    let tmp2 = crate::hop::geom::Box_ {
        lo: crate::hop::geom::Vec3::new(
            Int::from(b.lo.z),
            Int::from(b.lo.y),
            Int::from(b.lo.x),
        )?,
        hi: crate::hop::geom::Vec3::new(
            Int::from(b.hi.z),
            Int::from(b.hi.y),
            Int::from(b.hi.x),
        )?,
    };
    tmp1.r#box = tmp2;
    Ok(tmp1)
}

/// Fn `hop.tests.axes.flat`, `hop/tests/axes.slg:63`.
pub fn flat(low: Int, high: Int) -> R<crate::hop::geom::Box_> {
    Ok(crate::hop::geom::Box_ {
        lo: crate::hop::geom::Vec3::new(-500, low, -500)?,
        hi: crate::hop::geom::Vec3::new(500, high, 500)?,
    })
}

/// two boxes, two wide, share volume when they are less than two apart, and touch when it is two: along each axis, for on the others they lie in each other
///
/// Test `hop.tests.axes.boxes_meet_on_every_axis`, `hop/tests/axes.slg:16`.
pub fn boxes_meet_on_every_axis(_m: &mut Machine) -> R<()> {
    let one: crate::hop::geom::Box_ = crate::hop::geom::Box_ {
        lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
        hi: crate::hop::geom::Vec3::new(2, 2, 2)?,
    };
    for d in [-3_i128, -2_i128, -1_i128, 1_i128, 2_i128, 3_i128] {
        let beside: crate::hop::geom::Box_ = crate::hop::geom::shifted(
            &one,
            &crate::hop::geom::Vec3::new(d, 0, 0)?,
        )?;
        let above: crate::hop::geom::Box_ = crate::hop::geom::shifted(
            &one,
            &crate::hop::geom::Vec3::new(0, d, 0)?,
        )?;
        let behind: crate::hop::geom::Box_ = crate::hop::geom::shifted(
            &one,
            &crate::hop::geom::Vec3::new(0, 0, d)?,
        )?;
        for other in [beside.clone(), above.clone(), behind.clone()] {
            rt::assert(
                crate::hop::geom::overlaps(&one, &other)? == (rt::int::abs(d)? < 2),
            )?;
            rt::assert(
                crate::hop::geom::touches(&one, &other)? == (rt::int::abs(d)? <= 2),
            )?;
            rt::assert(
                crate::hop::geom::over(&one, &other)?
                    == (other == above || rt::int::abs(d)? < 2),
            )?;
        }
    }
    Ok(())
}

/// the nearest of two walls stops the body flush, 64 before it, whichever way it runs; and depth is as width
///
/// Test `hop.tests.axes.a_wall_stops_a_run`, `hop/tests/axes.slg:42`.
pub fn a_wall_stops_a_run(
    _m: &mut Machine,
    from: Int,
    v: Int,
) -> R<crate::hop::physics::Axis> {
    rt::digest::value("from", &from);
    rt::digest::value("v", &v);
    let walls: Vec<crate::hop::model::Solid> = vec![
        upright(100, 200)?,
        upright(90, 95)?,
        upright(-200, -100)?,
        upright(-95, -90)?,
    ];
    let along: crate::hop::physics::Axis = crate::hop::physics::slide_z(
        &crate::hop::geom::Vec3::new(0, 0, from)?,
        v,
        &rt::list::map(
            &walls,
            |it: &crate::hop::model::Solid| -> R<crate::hop::model::Solid> { turned(it) },
        )?,
    )?;
    rt::assert(
        crate::hop::physics::slide_x(
            &crate::hop::geom::Vec3::new(from, 0, 0)?,
            v,
            &walls,
        )? == along,
    )?;
    Ok(along.clone())
}

/// the higher of two floors holds the feet, the lower of two ceilings stops the head, 192 above them
///
/// Test `hop.tests.axes.floors_and_ceilings`, `hop/tests/axes.slg:66`.
pub fn floors_and_ceilings(
    _m: &mut Machine,
    from: Int,
    v: Int,
) -> R<crate::hop::physics::Fall> {
    rt::digest::value("from", &from);
    rt::digest::value("v", &v);
    let room: Vec<crate::hop::model::Solid> = rt::list::map(
        &[flat(-50, 0)?, flat(-50, 10)?, flat(300, 400)?, flat(310, 400)?],
        |it: &crate::hop::geom::Box_| -> R<crate::hop::model::Solid> {
            Ok(crate::hop::model::Solid {
                r#box: it.to_owned(),
                color: grey()?.to_owned(),
            })
        },
    )?;
    crate::hop::physics::fall(
        &crate::hop::geom::Vec3::new(0, from, 0)?,
        v,
        &room,
        &Vec::<crate::hop::physics::Placed>::new(),
    )
}

/// of the platforms that the feet pass, the highest catches them; of two alike, the first by number
///
/// Test `hop.tests.axes.platforms_catch_from_above`, `hop/tests/axes.slg:81`.
pub fn platforms_catch_from_above(
    _m: &mut Machine,
    from: Int,
    v: Int,
) -> R<crate::hop::physics::Fall> {
    rt::digest::value("from", &from);
    rt::digest::value("v", &v);
    let tops: Vec<crate::hop::physics::Placed> = vec![
        crate::hop::physics::Placed {
            no: 3,
            r#box: flat(0, 5)?,
        },
        crate::hop::physics::Placed {
            no: 2,
            r#box: flat(0, 10)?,
        },
        crate::hop::physics::Placed {
            no: 1,
            r#box: flat(0, 10)?,
        },
    ];
    crate::hop::physics::fall(
        &crate::hop::geom::Vec3::new(0, from, 0)?,
        v,
        &Vec::<crate::hop::model::Solid>::new(),
        &tops,
    )
}
