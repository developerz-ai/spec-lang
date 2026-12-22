//! Module `sheet.tests.formulas`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, R};
use crate::machine::Machine;

/// a formula written and read again is the same formula, whatever its shape
///
/// Test `sheet.tests.formulas.written_and_read_again`, `sheet/tests/formulas.slg:7`.
pub fn written_and_read_again(
    _m: &mut Machine,
    e: crate::sheet::formula::Expr,
) -> R<()> {
    rt::digest::value("e", &e);
    rt::assert(crate::sheet::reader::read(&crate::sheet::writer::text(&e)?)? == e)?;
    Ok(())
}
