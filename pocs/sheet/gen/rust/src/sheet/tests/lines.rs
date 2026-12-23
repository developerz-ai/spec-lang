//! Module `sheet.tests.lines`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, R};
use crate::machine::Machine;
use std::collections::BTreeMap;

/// a line that comes and goes again leaves everything as it was
///
/// Test `sheet.tests.lines.a_line_in_and_out_changes_nothing`, `sheet/tests/lines.slg:9`.
pub fn a_line_in_and_out_changes_nothing(
    m: &mut Machine,
    what: BTreeMap<
        crate::sheet::tests::corner::Spot,
        crate::sheet::tests::corner::Typed,
    >,
    near: crate::sheet::tests::corner::Near,
) -> R<()> {
    rt::digest::value("what", &what);
    rt::digest::value("near", &near);
    for s in what.keys().cloned().collect::<Vec<_>>() {
        crate::sheet::tests::corner::play(m, &s, rt::list::map_at(&what, &s)?)?;
    }
    let kept: BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content> = m
        .world
        .cells
        .clone();
    let worth: BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value> = m
        .world
        .values
        .clone();
    crate::sheet::tests::corner::insert(m, &near)?;
    crate::sheet::tests::corner::delete(m, &near)?;
    rt::assert(m.world.cells == kept)?;
    rt::assert(m.world.values == worth)?;
    Ok(())
}
