//! Module `sheet.csv`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range, Show};

/// the quote marks of this record, counted from 1, stand where the rules allow none, or one is never closed
///
/// Record `sheet.csv.BadCsv`, `sheet/csv.slg:3`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BadCsv {
    pub record: Int,
}

impl Show for BadCsv {
    fn show(&self) -> String {
        rt::show::record("BadCsv", &[("record", self.record.show())])
    }
}

/// a field that would be read as something else without quote marks gets them
///
/// Fn `sheet.csv.field`, `sheet/csv.slg:6`.
pub fn field(t: &str) -> R<String> {
    if !rt::list::any(
        &[String::from("\""), String::from(","), String::from("\n"), String::from("\r")],
        |it: &String| -> R<bool> { Ok(t.contains(it.as_str())) },
    )? {
        return Ok(t.to_owned());
    }
    let doubled: String = rt::text::replace(t, "\"", "\"\"")?;
    Ok(format!("\"{}\"", doubled))
}

/// Fn `sheet.csv.write`, `sheet/csv.slg:21`.
pub fn write(rows: &[Vec<String>]) -> R<String> {
    Ok(rt::list::map(rows, |it: &Vec<String>| -> R<String> { record(it) })?.join(""))
}

/// Fn `sheet.csv.record`, `sheet/csv.slg:23`.
pub fn record(fields: &[String]) -> R<String> {
    let line: String = rt::list::map(fields, |it: &String| -> R<String> { field(it) })?
        .join(",");
    Ok(format!("{}\r\n", line))
}

/// cut at its quote marks, a text is outside of quotes and inside by turns, and only what is outside has lines and commas. Two marks with nothing between them inside a field are one mark of it
///
/// Fn `sheet.csv.read`, `sheet/csv.slg:28`.
pub fn read(typed: &str) -> R<Vec<Vec<String>>> {
    let pieces: Vec<String> = rt::text::split(typed, "\"")?;
    let last: Int = rt::int::count(pieces.len()) - 1;
    let mut done: Vec<Vec<String>> = Vec::<Vec<String>>::new();
    let mut row: Vec<String> = Vec::<String>::new();
    let mut open: String = String::from("");
    let mut quoted: bool = false;
    for i in (Range {
        lo: 0,
        hi: last,
        inclusive: true,
    })
        .list()?
    {
        let piece: String = rt::list::at(&pieces, i)?.to_owned();
        if rt::int::modulo(i, 2)? == 1 {
            if i == last {
                return Err(
                    rt::fail("BadCsv", vec![(rt::int::count(done.len()) + 1).show()]),
                );
            }
            open = format!("{}{}", open, piece);
            quoted = true;
        } else if piece.is_empty() && 0 < i && i < last {
            open = format!("{}\"", open);
        } else {
            let lines: Vec<Vec<String>> = rt::list::map(
                &rt::text::split(&rt::text::replace(&piece, "\r\n", "\n")?, "\n")?,
                |it: &String| -> R<Vec<String>> { rt::text::split(it, ",") },
            )?;
            if quoted && !rt::list::first(rt::list::first(&lines)?)?.is_empty() {
                return Err(
                    rt::fail("BadCsv", vec![(rt::int::count(done.len()) + 1).show()]),
                );
            }
            let mut fields: Vec<String> = rt::list::concat(
                &rt::list::concat(
                    &row,
                    &[format!("{}{}", open, rt::list::first(rt::list::first(&lines)?)?)],
                ),
                &rt::list::drop(rt::list::first(&lines)?, 1)?,
            );
            if rt::int::count(lines.len()) > 1 {
                let tmp1 = fields.clone();
                done.push(tmp1);
                for line in rt::list::take(
                    &rt::list::drop(&lines, 1)?,
                    rt::int::count(lines.len()) - 2,
                )? {
                    let tmp2 = line.clone();
                    done.push(tmp2);
                }
                fields = rt::list::last(&lines)?.to_owned();
            }
            quoted = quoted && rt::int::count(lines.len()) == 1
                && rt::int::count(rt::list::first(&lines)?.len()) == 1;
            row = rt::list::take(&fields, rt::int::count(fields.len()) - 1)?;
            open = rt::list::last(&fields)?.to_owned();
            if i < last && !open.is_empty() {
                return Err(
                    rt::fail("BadCsv", vec![(rt::int::count(done.len()) + 1).show()]),
                );
            }
        }
    }
    Ok(
        if open.is_empty() && rt::int::count(row.len()) == 0 && !quoted {
            done.clone()
        } else {
            rt::list::concat(
                &done,
                &[rt::list::concat(&row, std::slice::from_ref(&open))],
            )
        },
    )
}
