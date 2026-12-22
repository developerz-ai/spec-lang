//! Module `sheet.circle`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Opt, R};
use std::collections::{BTreeMap, BTreeSet};

/// the shortest way from a cell through what it reads back to itself, the first in the order of cells when several are as short; none when it does not need itself
///
/// Fn `sheet.circle.through`, `sheet/circle.slg:5`.
pub fn through(
    start: &crate::sheet::cell::Cell,
    reads: &BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
) -> R<Vec<crate::sheet::cell::Cell>> {
    let mut ways: Vec<Vec<crate::sheet::cell::Cell>> = vec![vec![start.to_owned()]];
    let mut met: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
        crate::sheet::cell::Cell,
    >::new();
    while rt::int::count(ways.len()) > 0 {
        rt::budget::turn()?;
        let mut longer: Vec<Vec<crate::sheet::cell::Cell>> = Vec::<
            Vec<crate::sheet::cell::Cell>,
        >::new();
        for way in &ways {
            for to in match rt::handled(
                rt::catch(|| Ok(rt::list::map_get(reads, rt::list::last(way)?))),
            )? {
                Some(Opt::Some(x)) => x,
                _ => BTreeSet::<crate::sheet::cell::Cell>::new(),
            }
                .iter()
                .cloned()
                .collect::<Vec<_>>()
            {
                if to == *start {
                    return Ok(way.to_owned());
                }
                if !met.contains(&to) {
                    let tmp1 = to.clone();
                    met.insert(tmp1);
                    let tmp2 = rt::list::concat(way, std::slice::from_ref(&to));
                    longer.push(tmp2);
                }
            }
        }
        ways = longer.clone();
    }
    Ok(Vec::<crate::sheet::cell::Cell>::new())
}
