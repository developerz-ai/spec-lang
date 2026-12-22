//! Module `sheet.plain`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Opt, R};
use std::collections::{BTreeMap, BTreeSet};

/// for each block that is read, the cells that read it
///
/// Fn `sheet.plain.readers`, `sheet/plain.slg:15`.
pub fn readers(
    cells: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
) -> R<BTreeMap<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>> {
    let mut found: BTreeMap<
        crate::sheet::cell::Block,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>::new();
    for at in cells.keys().cloned().collect::<Vec<_>>() {
        for b in blocks_of(rt::list::map_at(cells, &at)?)? {
            let tmp1 = rt::list::union(
                &match rt::list::map_get(&found, &b) {
                    Opt::Some(x) => x,
                    Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
                },
                &BTreeSet::from([at.clone()]),
            );
            let tmp2 = b.clone();
            found.insert(tmp2, tmp1);
        }
    }
    Ok(found.clone())
}

/// which cells each cell reads, of those that hold anything
///
/// Fn `sheet.plain.reads`, `sheet/plain.slg:24`.
pub fn reads(
    cells: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
) -> R<BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>> {
    let mut found: BTreeMap<
        crate::sheet::cell::Cell,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>::new();
    for at in cells.keys().cloned().collect::<Vec<_>>() {
        let mut those: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
            crate::sheet::cell::Cell,
        >::new();
        for b in blocks_of(rt::list::map_at(cells, &at)?)? {
            for to in rt::list::filter(
                &cells.keys().cloned().collect::<Vec<_>>(),
                |it: &crate::sheet::cell::Cell| -> R<bool> {
                    crate::sheet::cell::holds(&b, it)
                },
            )? {
                let tmp1 = to.clone();
                those.insert(tmp1);
            }
        }
        if rt::int::count(those.len()) > 0 {
            let tmp2 = those.clone();
            let tmp3 = at.clone();
            found.insert(tmp3, tmp2);
        }
    }
    Ok(found.clone())
}

/// Fn `sheet.plain.blocks_of`, `sheet/plain.slg:37`.
pub fn blocks_of(
    c: &crate::sheet::content::Content,
) -> R<Vec<crate::sheet::cell::Block>> {
    Ok(
        match c {
            crate::sheet::content::Content::Formula { is: e, .. } => {
                crate::sheet::formula::reads(e)?
            }
            _ => Vec::<crate::sheet::cell::Block>::new(),
        },
    )
}

/// Fn `sheet.plain.worth`, `sheet/plain.slg:42`.
pub fn worth(
    c: &crate::sheet::content::Content,
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<crate::sheet::value::Value> {
    Ok(
        match c {
            crate::sheet::content::Content::Formula { is: e, .. } => {
                crate::sheet::calc::worth(e, sight)?
            }
            _ => crate::sheet::content::alone(c)?,
        },
    )
}

/// first what goes in a circle, then, time after time, whatever reads only cells that are known
///
/// Fn `sheet.plain.values`, `sheet/plain.slg:47`.
pub fn values(
    cells: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>> {
    let known: BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>> = reads(
        cells,
    )?;
    let mut found: BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value> = BTreeMap::<
        crate::sheet::cell::Cell,
        crate::sheet::value::Value,
    >::new();
    for at in cells.keys().cloned().collect::<Vec<_>>() {
        let way: Vec<crate::sheet::cell::Cell> = crate::sheet::circle::through(
            &at,
            &known,
        )?;
        if rt::int::count(way.len()) > 0 {
            let tmp1 = crate::sheet::value::Value::Bad {
                is: crate::sheet::value::Trouble::Circle {
                    through: way.clone(),
                },
            };
            let tmp2 = at.clone();
            found.insert(tmp2, tmp1);
        }
    }
    while rt::int::count(found.len()) < rt::int::count(cells.len()) {
        rt::budget::turn()?;
        for at in rt::list::filter(
            &cells.keys().cloned().collect::<Vec<_>>(),
            |it: &crate::sheet::cell::Cell| -> R<bool> { Ok(!found.contains_key(it)) },
        )? {
            let needed: Vec<crate::sheet::cell::Cell> = match rt::list::map_get(
                &known,
                &at,
            ) {
                Opt::Some(x) => x,
                Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
            }
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            if rt::list::all(
                &needed,
                |it: &crate::sheet::cell::Cell| -> R<bool> { Ok(found.contains_key(it)) },
            )? {
                let mut sight: BTreeMap<
                    crate::sheet::cell::Cell,
                    crate::sheet::value::Value,
                > = BTreeMap::<
                    crate::sheet::cell::Cell,
                    crate::sheet::value::Value,
                >::new();
                for c in &needed {
                    let tmp3 = rt::list::map_at(&found, c)?.to_owned();
                    let tmp4 = c.to_owned();
                    sight.insert(tmp4, tmp3);
                }
                let tmp5 = worth(rt::list::map_at(cells, &at)?, &sight)?;
                let tmp6 = at.clone();
                found.insert(tmp6, tmp5);
            }
        }
    }
    Ok(found.clone())
}
