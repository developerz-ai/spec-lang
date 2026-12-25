//! Module `sheet.tests.tables`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;

/// Type `sheet.tests.tables.Row`, `sheet/tests/tables.slg:5`.
/// Checked against `List[Text] where self.size >= 1` wherever a value of it is given.
pub type Row = Vec<String>;

/// The claim `self.size >= 1`.
pub fn row_holds(self_: &[String]) -> R<bool> {
    Ok(rt::int::count(self_.len()) >= 1)
}

/// what is written is read back, whatever is in the fields, with every row as long as the longest; a record has a field at least, for a line has
///
/// Test `sheet.tests.tables.written_and_read_again`, `sheet/tests/tables.slg:7`.
pub fn written_and_read_again(_m: &mut Machine, rows: Vec<Vec<String>>) -> R<()> {
    rt::claim(
        crate::conform::list_row(&rows)?,
        "argument `rows` of sheet.tests.tables.written_and_read_again",
    )?;
    rt::digest::value("rows", &rows);
    let widest: Int = rt::handled(
            rt::list::greatest_of(
                &rows,
                |it: &Vec<String>| -> R<Int> { Ok(rt::int::count(it.len())) },
            ),
        )?
        .unwrap_or_default();
    rt::assert(
        crate::sheet::csv::read(&crate::sheet::csv::write(&rows)?)?
            == rt::list::map(
                &rows,
                |it: &Vec<String>| -> R<Vec<String>> {
                    Ok(
                        rt::list::concat(
                            it,
                            &rt::list::map(
                                &(Range {
                                    lo: rt::int::count(it.len()) + 1,
                                    hi: widest,
                                    inclusive: true,
                                })
                                    .list()?,
                                |_: &Int| -> R<String> { Ok(String::from("")) },
                            )?,
                        ),
                    )
                },
            )?,
    )?;
    Ok(())
}
