//! Module `together.tests.page`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// Type `together.tests.page.Side`, `together/tests/page.slg:7`.
/// Checked against `1..=2` wherever a value of it is given.
pub type Side = Int;

/// one keystroke at one side, and whether somebody pulled the plug before it
///
/// Record `together.tests.page.Stroke`, `together/tests/page.slg:9`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stroke {
    pub side: i64,
    pub at: i64,
    pub add: String,
    pub plug: bool,
}

impl Show for Stroke {
    fn show(&self) -> String {
        rt::show::record(
            "Stroke",
            &[
                ("side", Int::from(self.side).show()),
                ("at", Int::from(self.at).show()),
                ("add", self.add.show()),
                ("plug", self.plug.show()),
            ],
        )
    }
}

impl Stroke {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(side: Int, at: Int, add: String, plug: bool) -> R<Self> {
        rt::claim(crate::conform::side_2(&side)?, "field `side`")?;
        rt::claim(crate::conform::range_0_5(&at)?, "field `at`")?;
        rt::claim(crate::conform::few(&add)?, "field `add`")?;
        Ok(Stroke {
            side: rt::word::fit::<i64>(side)?,
            at: rt::word::fit::<i64>(at)?,
            add,
            plug,
        })
    }
}

/// while the wire is whole, both read the same, and nothing is on its way
///
/// Test `together.tests.page.joined_they_read_the_same`, `together/tests/page.slg:12`.
pub fn joined_they_read_the_same(m: &mut Machine, strokes: Vec<Stroke>) -> R<()> {
    rt::digest::value("strokes", &strokes);
    for s in &strokes {
        if s.plug {
            crate::together::page::flip(m)?;
        }
        let was: String = crate::together::page::text(m, Int::from(s.side))?;
        let at: Int = Int::from(s.at).min(rt::text::size(&was));
        if s.add.is_empty() {
            match rt::handled(crate::together::page::undo(m, Int::from(s.side)))? {
                Some(x) => x,
                None => crate::together::page::flip(m)?,
            };
        } else {
            crate::together::page::typed(
                m,
                Int::from(s.side),
                &format!(
                    "{}{}{}",
                    rt::text::take(&was, at),
                    s.add,
                    rt::text::drop(&was, at),
                ),
                at + rt::text::size(&s.add),
            )?;
        }
        rt::assert(
            crate::together::page::is_apart(m)?
                || {
                    let tmp1 = crate::together::page::text(m, 1)?;
                    tmp1 == crate::together::page::text(m, 2)?
                        && {
                            let tmp2 = crate::together::page::held_back(m, 1)?;
                            rt::list::concat(
                                &tmp2,
                                &crate::together::page::held_back(m, 2)?,
                            ) == Vec::<String>::new()
                        }
                },
        )?;
    }
    Ok(())
}

/// Test `together.tests.page.cut_and_joined_again`, `together/tests/page.slg:28`.
pub fn cut_and_joined_again(m: &mut Machine) -> R<()> {
    crate::together::page::typed(m, 1, "milk", 4)?;
    rt::assert(
        crate::together::page::text(m, 2)? == "milk"
            && crate::together::page::caret_at(m, 2)? == 0,
    )?;
    crate::together::page::flip(m)?;
    crate::together::page::typed(m, 1, "milk, eggs", 10)?;
    crate::together::page::pointed(m, 2, 4)?;
    crate::together::page::typed(m, 2, "milk, bread", 11)?;
    rt::assert(
        crate::together::page::text(m, 1)? == "milk, eggs"
            && crate::together::page::held_back(m, 1)?
                == vec![String::from("2.1 edit 1.1.3 - - , bread")],
    )?;
    crate::together::page::flip(m)?;
    rt::assert(
        crate::together::page::text(m, 1)? == "milk, eggs, bread"
            && {
                let tmp1 = crate::together::page::text(m, 2)?;
                tmp1 == crate::together::page::text(m, 1)?
            },
    )?;
    rt::assert(
        crate::together::page::caret_at(m, 1)? == 10
            && crate::together::page::caret_at(m, 2)? == 17,
    )?;
    rt::assert(
        crate::together::page::pieces(m, 2)?
            == vec![
                crate::together::page::Piece::new(String::from("milk, eggs"), 1, false)?,
                crate::together::page::Piece::new(String::from(", bread"), 2, false)?,
            ],
    )?;
    Ok(())
}

/// the caret of one stays where it was in what they read, though the other types in front of it
///
/// Test `together.tests.page.a_caret_moves_with_its_character`, `together/tests/page.slg:43`.
pub fn a_caret_moves_with_its_character(m: &mut Machine) -> R<()> {
    crate::together::page::typed(m, 1, "bread", 5)?;
    crate::together::page::pointed(m, 2, 2)?;
    crate::together::page::typed(m, 1, "rye bread", 4)?;
    rt::assert(
        crate::together::page::caret_at(m, 2)? == 6
            && crate::together::page::caret_at(m, 1)? == 4,
    )?;
    crate::together::page::typed(m, 1, "rye ", 4)?;
    rt::assert(
        crate::together::page::caret_at(m, 2)? == 4
            && crate::together::page::caret_at(m, 1)? == 4,
    )?;
    crate::together::page::undo(m, 1)?;
    rt::assert(
        crate::together::page::text(m, 2)? == "rye bread"
            && crate::together::page::caret_at(m, 2)? == 6,
    )?;
    Ok(())
}

/// a caret goes where somebody points, up to the end of the text and no further
///
/// Test `together.tests.page.a_caret_stands_in_the_text`, `together/tests/page.slg:55`.
pub fn a_caret_stands_in_the_text(m: &mut Machine, now: String, at: Int) -> R<()> {
    rt::claim(
        crate::conform::few(&now)?,
        "argument `now` of together.tests.page.a_caret_stands_in_the_text",
    )?;
    rt::claim(
        crate::conform::range_0_3(&at)?,
        "argument `at` of together.tests.page.a_caret_stands_in_the_text",
    )?;
    rt::digest::value("now", &now);
    rt::digest::value("at", &at);
    if !now.is_empty() {
        crate::together::page::typed(m, 2, &now, 0)?;
    }
    if at <= rt::text::size(&now) {
        crate::together::page::pointed(m, 1, at)?;
        rt::assert(crate::together::page::caret_at(m, 1)? == at)?;
    } else {
        let tmp1 = rt::settle(crate::together::page::pointed(m, 1, at))?;
        rt::expect_fail(tmp1, "PastTheEnd", vec![])?;
    }
    Ok(())
}

/// Test `together.tests.page.undo_is_ones_own`, `together/tests/page.slg:66`.
pub fn undo_is_ones_own(m: &mut Machine) -> R<()> {
    crate::together::page::typed(m, 1, "ab", 2)?;
    crate::together::page::typed(m, 2, "aXb", 2)?;
    crate::together::page::undo(m, 1)?;
    rt::assert(
        crate::together::page::text(m, 1)? == "X"
            && crate::together::page::text(m, 2)? == "X",
    )?;
    let tmp1 = rt::settle(crate::together::page::undo(m, 1))?;
    rt::expect_fail(tmp1, "NothingToUndo", vec![])?;
    crate::together::page::redo(m, 1)?;
    rt::assert(crate::together::page::text(m, 2)? == "aXb")?;
    rt::assert(
        rt::list::map(
            &crate::together::page::pieces(m, 1)?,
            |it: &crate::together::page::Piece| -> R<String> { Ok(it.text.clone()) },
        )? == vec![String::from("a"), String::from("X"), String::from("b")],
    )?;
    Ok(())
}

/// Test `together.tests.page.what_is_erased_still_marks_its_place`, `together/tests/page.slg:77`.
pub fn what_is_erased_still_marks_its_place(m: &mut Machine) -> R<()> {
    crate::together::page::typed(m, 1, "abc", 3)?;
    crate::together::page::typed(m, 2, "ac", 1)?;
    rt::assert(
        rt::list::map(
            &crate::together::page::pieces(m, 1)?,
            |it: &crate::together::page::Piece| -> R<bool> { Ok(it.gone) },
        )? == vec![false, true, false],
    )?;
    let tmp1 = rt::settle(crate::together::page::typed(m, 1, "ac", 2))?;
    rt::expect_fail(tmp1, "NothingToDo", vec![])?;
    Ok(())
}
