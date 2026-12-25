//! Module `sheet.cell`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;

/// ten thousand rows and the columns A to ZZ
///
/// Type `sheet.cell.RowNo`, `sheet/cell.slg:5`.
/// Checked against `1..=10000` wherever a value of it is given.
pub type RowNo = Int;

/// Type `sheet.cell.ColNo`, `sheet/cell.slg:8`.
/// Checked against `1..=702` wherever a value of it is given.
pub type ColNo = Int;

/// the row first, so that cells in order are read like a page, and like a CSV file
///
/// Record `sheet.cell.Cell`, `sheet/cell.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub row: i64,
    pub col: i64,
}

impl Show for Cell {
    fn show(&self) -> String {
        rt::show::record(
            "Cell",
            &[("row", Int::from(self.row).show()), ("col", Int::from(self.col).show())],
        )
    }
}

impl Cell {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(row: Int, col: Int) -> R<Self> {
        rt::claim(crate::conform::row_no(&row)?, "field `row`")?;
        rt::claim(crate::conform::col_no(&col)?, "field `col`")?;
        Ok(Cell {
            row: rt::word::fit::<i64>(row)?,
            col: rt::word::fit::<i64>(col)?,
        })
    }
}

/// a rectangle of cells, both corners in it
///
/// Record `sheet.cell.Block`, `sheet/cell.slg:16`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Block {
    pub top: i64,
    pub left: i64,
    pub bottom: i64,
    pub right: i64,
}

impl Show for Block {
    fn show(&self) -> String {
        rt::show::record(
            "Block",
            &[
                ("top", Int::from(self.top).show()),
                ("left", Int::from(self.left).show()),
                ("bottom", Int::from(self.bottom).show()),
                ("right", Int::from(self.right).show()),
            ],
        )
    }
}

impl Block {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(top: Int, left: Int, bottom: Int, right: Int) -> R<Self> {
        rt::claim(crate::conform::row_no(&top)?, "field `top`")?;
        rt::claim(crate::conform::col_no(&left)?, "field `left`")?;
        rt::claim(crate::conform::row_no(&bottom)?, "field `bottom`")?;
        rt::claim(crate::conform::col_no(&right)?, "field `right`")?;
        Ok(Block {
            top: rt::word::fit::<i64>(top)?,
            left: rt::word::fit::<i64>(left)?,
            bottom: rt::word::fit::<i64>(bottom)?,
            right: rt::word::fit::<i64>(right)?,
        })
    }
}

/// Sum `sheet.cell.Line`, `sheet/cell.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    Row { row: Int },
    Col { col: Int },
}

impl Show for Line {
    fn show(&self) -> String {
        match self {
            Line::Row { row } => rt::show::record("Row", &[("row", row.show())]),
            Line::Col { col } => rt::show::record("Col", &[("col", col.show())]),
        }
    }
}

impl Line {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_row(row: Int) -> R<Self> {
        rt::claim(crate::conform::row_no(&row)?, "field `row`")?;
        Ok(Line::Row { row })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_col(col: Int) -> R<Self> {
        rt::claim(crate::conform::col_no(&col)?, "field `col`")?;
        Ok(Line::Col { col })
    }
}

/// Constant `sheet.cell.last_row`, `sheet/cell.slg:10`.
pub const LAST_ROW: Int = 10000;

/// Constant `sheet.cell.last_col`, `sheet/cell.slg:11`.
pub const LAST_COL: Int = 702;

/// Constant `sheet.cell.alphabet`, `sheet/cell.slg:21`.
pub const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Fn `sheet.cell.letter`, `sheet/cell.slg:23`.
pub fn letter(n: Int) -> R<String> {
    Ok(rt::text::take(&rt::text::drop(ALPHABET, n), 1))
}

/// Fn `sheet.cell.letters`, `sheet/cell.slg:25`.
pub fn letters(col: Int) -> R<String> {
    rt::claim(crate::conform::col_no(&col)?, "argument `col` of sheet.cell.letters")?;
    let last: Int = rt::int::modulo(col - 1, 26)?;
    let before: Int = crate::sheet::number::quotient((col - 1) - last, 26)?;
    Ok(
        if before == 0 {
            letter(last)?
        } else {
            format!("{}{}", letter(rt::int::sub(before, 1)?)?, letter(last)?)
        },
    )
}

/// Fn `sheet.cell.col_named`, `sheet/cell.slg:32`.
pub fn col_named(typed: &str) -> R<Opt<Int>> {
    let result: Opt<Int> = 'b1: {
        let codes: Vec<u8> = rt::bytes::words(
            &rt::bytes::of_text(&rt::text::lower(typed)),
        );
        let tmp1 = 1;
        if !(({
            let tmp2 = rt::text::size(typed);
            tmp1 <= tmp2
                && {
                    let tmp3 = 2;
                    tmp2 <= tmp3
                }
        })
            && rt::list::all(
                &codes,
                |&it: &u8| -> R<bool> { Ok((97_u8..=122_u8).contains(&it)) },
            )?)
        {
            break 'b1 Opt::None;
        }
        Opt::Some(
            rt::list::fold(
                &codes,
                0,
                |n: Int, &code: &u8| -> R<Int> {
                    rt::int::sub(
                        rt::int::add(rt::int::mul(n, 26)?, Int::from(code))?,
                        96,
                    )
                },
            )?,
        )
    };
    rt::claim(
        crate::conform::option_col_no(&result)?,
        "the result of sheet.cell.col_named",
    )?;
    Ok(result)
}

/// Fn `sheet.cell.row_named`, `sheet/cell.slg:48`.
pub fn row_named(typed: &str) -> R<Opt<Int>> {
    let result: Opt<Int> = 'b1: {
        let codes: Vec<u8> = rt::bytes::words(&rt::bytes::of_text(typed));
        let tmp1 = 1;
        if (!(({
            let tmp2 = rt::text::size(typed);
            tmp1 <= tmp2
                && {
                    let tmp3 = 5;
                    tmp2 <= tmp3
                }
        })
            && rt::list::all(
                &codes,
                |&it: &u8| -> R<bool> { Ok((48_u8..=57_u8).contains(&it)) },
            )?)) || typed.starts_with("0")
        {
            break 'b1 Opt::None;
        }
        let no: Int = rt::list::fold(
            &codes,
            0,
            |n: Int, &code: &u8| -> R<Int> {
                rt::int::sub(rt::int::add(rt::int::mul(n, 10)?, Int::from(code))?, 48)
            },
        )?;
        if no > LAST_ROW { Opt::None } else { Opt::Some(no) }
    };
    rt::claim(
        crate::conform::option_row_no(&result)?,
        "the result of sheet.cell.row_named",
    )?;
    Ok(result)
}

/// Fn `sheet.cell.name`, `sheet/cell.slg:66`.
pub fn name(at: &Cell) -> R<String> {
    Ok(format!("{}{}", letters(Int::from(at.col))?, Int::from(at.row).show()))
}

/// the letters end where the digits begin
///
/// Fn `sheet.cell.named`, `sheet/cell.slg:69`.
pub fn named(typed: &str) -> R<Opt<Cell>> {
    let split: Int = match rt::list::position(
        &rt::bytes::words(&rt::bytes::of_text(typed)),
        |&it: &u8| -> R<bool> { Ok((48_u8..=57_u8).contains(&it)) },
    )? {
        Opt::Some(x) => x,
        Opt::None => rt::text::size(typed),
    };
    let tmp1 = (
        row_named(&rt::text::drop(typed, split))?,
        col_named(&rt::text::take(typed, split))?,
    );
    Ok(
        if let Opt::Some(row) = &tmp1.0 && let Opt::Some(col) = &tmp1.1 {
            Opt::Some(Cell::new(*row, *col)?)
        } else {
            Opt::None
        },
    )
}

/// Fn `sheet.cell.just`, `sheet/cell.slg:87`.
pub fn just(at: &Cell) -> R<Block> {
    Block::new(
        Int::from(at.row),
        Int::from(at.col),
        Int::from(at.row),
        Int::from(at.col),
    )
}

/// Fn `sheet.cell.holds`, `sheet/cell.slg:89`.
pub fn holds(b: &Block, at: &Cell) -> R<bool> {
    Ok(b.top <= at.row && at.row <= b.bottom && b.left <= at.col && at.col <= b.right)
}

/// Fn `sheet.cell.size_of`, `sheet/cell.slg:92`.
pub fn size_of(b: &Block) -> R<Int> {
    Ok(
        ((Int::from(b.bottom) - Int::from(b.top)) + 1)
            * ((Int::from(b.right) - Int::from(b.left)) + 1),
    )
}

/// row by row, as a person reads
///
/// Fn `sheet.cell.cells_of`, `sheet/cell.slg:95`.
pub fn cells_of(b: &Block) -> R<Vec<Cell>> {
    rt::list::flat_map(
        &(Range {
            lo: Int::from(b.top),
            hi: Int::from(b.bottom),
            inclusive: true,
        })
            .list()?,
        |&row: &Int| -> R<Vec<Cell>> {
            rt::list::map(
                &(Range {
                    lo: Int::from(b.left),
                    hi: Int::from(b.right),
                    inclusive: true,
                })
                    .list()?,
                |&col: &Int| -> R<Cell> { Cell::new(row, col) },
            )
        },
    )
}

/// Test `sheet.cell.a_name_is_read_as_its_cell`, `sheet/cell.slg:99`.
pub fn a_name_is_read_as_its_cell(_m: &mut Machine, at: Cell) -> R<()> {
    rt::digest::value("at", &at);
    rt::assert(named(&name(&at)?)? == Opt::Some(at.clone()))?;
    Ok(())
}
