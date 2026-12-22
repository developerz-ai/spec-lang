//! Module `sheet.tests.circles`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// Record `sheet.tests.circles.Typing`, `sheet/tests/circles.slg:52`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Typing {
    pub at: crate::sheet::tests::corner::Spot,
    pub what: crate::sheet::tests::corner::Typed,
}

impl Show for Typing {
    fn show(&self) -> String {
        rt::show::record("Typing", &[("at", self.at.show()), ("what", self.what.show())])
    }
}

/// everything a cell needs, one step further each time until nothing is new
///
/// Fn `sheet.tests.circles.needs`, `sheet/tests/circles.slg:13`.
pub fn needs(
    start: &crate::sheet::cell::Cell,
    reads: &BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
) -> R<BTreeSet<crate::sheet::cell::Cell>> {
    let mut known: BTreeSet<crate::sheet::cell::Cell> = match rt::list::map_get(
        reads,
        start,
    ) {
        Opt::Some(x) => x,
        Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
    };
    let mut size: Int = 0;
    while size < rt::int::count(known.len()) {
        rt::budget::turn()?;
        size = rt::int::count(known.len());
        for c in known.iter().cloned().collect::<Vec<_>>() {
            known = rt::list::union(
                &known,
                &match rt::list::map_get(reads, &c) {
                    Opt::Some(x) => x,
                    Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
                },
            );
        }
    }
    Ok(known.clone())
}

/// Fn `sheet.tests.circles.as_cells`, `sheet/tests/circles.slg:24`.
pub fn as_cells(
    who: &BTreeMap<
        crate::sheet::tests::corner::Spot,
        BTreeSet<crate::sheet::tests::corner::Spot>,
    >,
) -> R<BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>> {
    let mut found: BTreeMap<
        crate::sheet::cell::Cell,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>::new();
    for s in who.keys().cloned().collect::<Vec<_>>() {
        let mut those: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
            crate::sheet::cell::Cell,
        >::new();
        for to in rt::list::map_at(who, &s)?.iter().cloned().collect::<Vec<_>>() {
            let tmp1 = crate::sheet::tests::corner::at(&to)?;
            those.insert(tmp1);
        }
        let tmp2 = those.clone();
        let tmp3 = crate::sheet::tests::corner::at(&s)?;
        found.insert(tmp3, tmp2);
    }
    Ok(found.clone())
}

/// the way round that a value names
///
/// Fn `sheet.tests.circles.ring`, `sheet/tests/circles.slg:46`.
pub fn ring(v: &crate::sheet::value::Value) -> R<Vec<crate::sheet::cell::Cell>> {
    Ok(
        if let crate::sheet::value::Value::Bad { is: tmp1, .. } = v
            && let crate::sheet::value::Trouble::Circle { through: way, .. } = tmp1
        {
            way.to_owned()
        } else {
            Vec::<crate::sheet::cell::Cell>::new()
        },
    )
}

/// the way round that an error names is one: it begins at the cell that has the error, each cell of it reads the next, and the last the first. A cell that needs itself has one, and no other cell
///
/// Test `sheet.tests.circles.a_named_circle_is_one`, `sheet/tests/circles.slg:34`.
pub fn a_named_circle_is_one(
    _m: &mut Machine,
    who: BTreeMap<
        crate::sheet::tests::corner::Spot,
        BTreeSet<crate::sheet::tests::corner::Spot>,
    >,
) -> R<()> {
    rt::digest::value("who", &who);
    let reads: BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>> = as_cells(
        &who,
    )?;
    for s in who.keys().cloned().collect::<Vec<_>>() {
        let start: crate::sheet::cell::Cell = crate::sheet::tests::corner::at(&s)?;
        let way: Vec<crate::sheet::cell::Cell> = crate::sheet::circle::through(
            &start,
            &reads,
        )?;
        rt::assert(
            (rt::int::count(way.len()) > 0) == needs(&start, &reads)?.contains(&start),
        )?;
        rt::assert(
            way == Vec::<crate::sheet::cell::Cell>::new()
                || *rt::list::first(&way)? == start,
        )?;
        rt::assert(
            rt::list::all(
                &(Range {
                    lo: 0,
                    hi: rt::int::count(way.len()),
                    inclusive: false,
                })
                    .list()?,
                |&i: &Int| -> R<bool> {
                    let tmp1 = rt::list::at(
                            &way,
                            rt::int::modulo(i + 1, rt::int::count(way.len()))?,
                        )?
                        .to_owned();
                    Ok({
                        let tmp2 = match rt::handled(
                            rt::catch(|| Ok(
                                rt::list::map_get(&reads, rt::list::at(&way, i)?),
                            )),
                        )? {
                            Some(Opt::Some(x)) => x,
                            _ => BTreeSet::<crate::sheet::cell::Cell>::new(),
                        };
                        tmp2.contains(&tmp1)
                    })
                },
            )?,
        )?;
    }
    Ok(())
}

/// whatever was typed before, a cell is said to go in a circle when it needs itself, and only then: one that reads a circle, or stands between two, has their error and is not in it
///
/// Test `sheet.tests.circles.in_a_circle_when_it_needs_itself`, `sheet/tests/circles.slg:54`.
pub fn in_a_circle_when_it_needs_itself(m: &mut Machine, typed: Vec<Typing>) -> R<()> {
    rt::digest::value("typed", &typed);
    for t in &typed {
        crate::sheet::tests::corner::play(m, &t.at, &t.what)?;
    }
    let reads: BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>> = crate::sheet::plain::reads(
        &m.world.cells,
    )?;
    for c in m.world.values.keys().cloned().collect::<Vec<_>>() {
        rt::assert(
            ring(rt::list::map_at(&m.world.values, &c)?)?.contains(&c)
                == needs(&c, &reads)?.contains(&c),
        )?;
    }
    Ok(())
}
