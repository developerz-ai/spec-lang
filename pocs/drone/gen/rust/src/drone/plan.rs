//! Module `drone.plan`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use crate::rt::float::Float;

/// Constant `drone.plan.DIGITS`, `drone/plan.slg:5`.
pub fn digits() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("0"),
                    String::from("1"),
                    String::from("2"),
                    String::from("3"),
                    String::from("4"),
                    String::from("5"),
                    String::from("6"),
                    String::from("7"),
                    String::from("8"),
                    String::from("9"),
                ],
            )
        },
    )
}

/// no point is as far off as this
///
/// Constant `drone.plan.FAR`, `drone/plan.slg:7`.
pub const FAR: Int = 1000;

/// Constant `drone.plan.MOST_POINTS`, `drone/plan.slg:10`.
pub const MOST_POINTS: Int = 20;

/// Fn `drone.plan.read`, `drone/plan.slg:12`.
pub fn read(plan: &str) -> R<Vec<crate::drone::pilot::Point>> {
    let words: Vec<String> = rt::list::filter(
        &rt::text::split(plan, " ")?,
        |it: &String| -> R<bool> { Ok(!it.is_empty()) },
    )?;
    if rt::int::count(words.len()) < 2 || rt::int::count(words.len()) > MOST_POINTS {
        return Err(rt::fail("NoPlan", vec![]));
    }
    rt::list::map(&words, |w: &String| -> R<crate::drone::pilot::Point> { point(w) })
}

/// Fn `drone.plan.point`, `drone/plan.slg:33`.
pub fn point(w: &str) -> R<crate::drone::pilot::Point> {
    let parts: Vec<String> = rt::text::split(w, ",")?;
    if rt::int::count(parts.len()) != 2 {
        return Err(rt::fail("NoPlan", vec![]));
    }
    Ok(crate::drone::pilot::Point {
        x: metres(rt::list::at(&parts, 0)?)?,
        z: metres(rt::list::at(&parts, 1)?)?,
    })
}

/// whole metres, or with up to three places behind the point
///
/// Fn `drone.plan.metres`, `drone/plan.slg:39`.
pub fn metres(t: &str) -> R<crate::units::FloatM> {
    let below: bool = t.starts_with("-");
    let parts: Vec<String> = rt::text::split(
        &(if below { rt::text::drop(t, 1) } else { t.to_owned() }),
        ".",
    )?;
    if rt::int::count(parts.len()) > 2 {
        return Err(rt::fail("NoPlan", vec![]));
    }
    let places: String = match rt::list::get(&parts, 1) {
        Opt::Some(x) => x,
        Opt::None => String::from("000"),
    };
    if rt::text::size(&places) > 3 {
        return Err(rt::fail("NoPlan", vec![]));
    }
    let whole: Int = whole_number(rt::list::at(&parts, 0)?)?;
    if whole >= FAR {
        return Err(rt::fail("NoPlan", vec![]));
    }
    let size: crate::units::FloatM = crate::units::FloatM(
        Float::ratio(
            rt::int::add(
                rt::int::mul(whole, 1000)?,
                rt::int::mul(
                    whole_number(&places)?,
                    rt::int::pow(10, 3 - rt::text::size(&places))?,
                )?,
            )?,
            1,
        ) * (Float::new(0.001)),
    );
    Ok(if below { crate::units::FloatM(-size.0) } else { size })
}

/// Fn `drone.plan.whole_number`, `drone/plan.slg:52`.
pub fn whole_number(t: &str) -> R<Int> {
    if rt::text::size(t) == 0 {
        return Err(rt::fail("NoPlan", vec![]));
    }
    let letters: Vec<String> = rt::list::map(
        &(Range {
            lo: 0,
            hi: rt::text::size(t),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<String> { Ok(rt::text::take(&rt::text::drop(t, i), 1)) },
    )?;
    rt::list::fold(
        &letters,
        0,
        |n: Int, c: &String| -> R<Int> {
            rt::int::add(
                rt::int::mul(10, n)?,
                match rt::handled(
                    rt::catch(|| rt::list::position(
                        digits()?,
                        |it: &String| -> R<bool> { Ok(*it == *c) },
                    )),
                )? {
                    Some(Opt::Some(x)) => x,
                    _ => return Err(rt::fail("NoPlan", vec![])),
                },
            )
        },
    )
}

/// Test `drone.plan.the_most_points`, `drone/plan.slg:58`.
pub fn the_most_points(_m: &mut Machine) -> R<()> {
    let points: String = rt::list::map(
            &(Range {
                lo: 1,
                hi: MOST_POINTS,
                inclusive: true,
            })
                .list()?,
            |&n: &Int| -> R<String> { Ok(format!("{},10", n.show())) },
        )?
        .join(" ");
    rt::assert(rt::int::count(read(&points)?.len()) == MOST_POINTS)?;
    let tmp1 = rt::settle(read(&format!("{} 0,10", points)))?;
    rt::expect_fail(tmp1, "NoPlan", vec![])?;
    Ok(())
}
