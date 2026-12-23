//! Module `sheet.tests.contents`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// Constant `sheet.tests.contents.some_pieces`, `sheet/tests/contents.slg:6`.
pub fn some_pieces() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("1"),
                    String::from("0.50"),
                    String::from("A1"),
                    String::from("$b$2"),
                    String::from(":"),
                    String::from(","),
                    String::from("("),
                    String::from(")"),
                    String::from("+"),
                    String::from("-"),
                    String::from("*"),
                    String::from("^"),
                    String::from("&"),
                    String::from("="),
                    String::from("<>"),
                    String::from("<"),
                    String::from("%"),
                    String::from("\"a\""),
                    String::from("sum("),
                    String::from("true"),
                    String::from("tax"),
                    String::from(" "),
                    String::from("#REF!"),
                    String::from("."),
                ],
            )
        },
    )
}

/// what a cell holds, shown and typed again, is what it holds: nothing is lost by opening a cell and leaving it
///
/// Test `sheet.tests.contents.shown_and_typed_again`, `sheet/tests/contents.slg:11`.
pub fn shown_and_typed_again(_m: &mut Machine, typed: String) -> R<()> {
    rt::digest::value("typed", &typed);
    let kept: crate::sheet::content::Content = match rt::handled(
        crate::sheet::content::read(&typed),
    )? {
        Some(Opt::Some(x)) => x,
        _ => {
            crate::sheet::content::Content::Words {
                is: String::from(""),
            }
        }
    };
    rt::assert(
        crate::sheet::content::read(&crate::sheet::content::text(&kept)?)?
            == Opt::Some(kept.clone()),
    )?;
    Ok(())
}

/// the same of what formulas are made of, in any order: a drawn text is seldom a formula
///
/// Test `sheet.tests.contents.shown_and_typed_again_in_pieces`, `sheet/tests/contents.slg:17`.
pub fn shown_and_typed_again_in_pieces(_m: &mut Machine, pieces: Vec<Int>) -> R<()> {
    rt::claim(
        crate::conform::list_range_0_24_open(&pieces)?,
        "argument `pieces` of sheet.tests.contents.shown_and_typed_again_in_pieces",
    )?;
    rt::digest::value("pieces", &pieces);
    let typed: String = rt::list::map(
            &pieces,
            |&it: &Int| -> R<String> { Ok(rt::list::at(some_pieces()?, it)?.to_owned()) },
        )?
        .join("");
    let kept: crate::sheet::content::Content = match rt::handled(
        crate::sheet::content::read(&format!("={}", typed)),
    )? {
        Some(Opt::Some(x)) => x,
        _ => {
            crate::sheet::content::Content::Words {
                is: String::from(""),
            }
        }
    };
    rt::assert(
        crate::sheet::content::read(&crate::sheet::content::text(&kept)?)?
            == Opt::Some(kept.clone()),
    )?;
    Ok(())
}

/// a formula in a cell is shown as something that is read as that formula
///
/// Test `sheet.tests.contents.a_formula_shown_and_typed_again`, `sheet/tests/contents.slg:24`.
pub fn a_formula_shown_and_typed_again(
    _m: &mut Machine,
    kept: crate::sheet::content::Content,
) -> R<()> {
    rt::digest::value("kept", &kept);
    rt::assert(
        ((matches!(&kept, crate::sheet::content::Content::Unread { .. }))
            || rt::text::size(&crate::sheet::content::text(&kept)?) > 1000)
            || crate::sheet::content::read(&crate::sheet::content::text(&kept)?)?
                == Opt::Some(kept.clone()),
    )?;
    Ok(())
}
