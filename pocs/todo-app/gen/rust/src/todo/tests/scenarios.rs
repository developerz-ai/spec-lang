//! Module `todo.tests.scenarios`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `todo.tests.scenarios.letters`, `todo/tests/scenarios.slg:73`.
pub fn letters(n: Int) -> R<String> {
    Ok(
        rt::list::map(
                &(Range {
                    lo: 1,
                    hi: n,
                    inclusive: true,
                })
                    .list()?,
                |_: &Int| -> R<String> { Ok(String::from("a")) },
            )?
            .join(""),
    )
}

/// Test `todo.tests.scenarios.numbers_start_at_one`, `todo/tests/scenarios.slg:10`.
pub fn numbers_start_at_one(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(crate::todo::board::add(m, "milk", None, None))?;
    rt::expect_value(tmp1, 1)?;
    let tmp2 = rt::settle(
        crate::todo::board::add(
            m,
            "bread",
            None,
            Some(BTreeSet::from([String::from("shop"), String::from("home")])),
        ),
    )?;
    rt::expect_value(tmp2, 2)?;
    rt::assert(crate::machine::out_text(m)? == "added 1\nadded 2\n")?;
    Ok(())
}

/// Test `todo.tests.scenarios.numbers_are_never_reused`, `todo/tests/scenarios.slg:16`.
pub fn numbers_are_never_reused(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(crate::todo::board::add(m, "a", None, None))?;
    rt::expect_value(tmp1, 1)?;
    let tmp2 = rt::settle(crate::todo::board::add(m, "b", None, None))?;
    rt::expect_value(tmp2, 2)?;
    crate::todo::board::remove(m, 2)?;
    rt::assert(!m.world.tasks.contains_key(&2))?;
    let tmp3 = rt::settle(crate::todo::board::add(m, "c", None, None))?;
    rt::expect_value(tmp3, 3)?;
    rt::assert(
        crate::machine::out_text(m)? == "added 1\nadded 2\nremoved 2\nadded 3\n",
    )?;
    Ok(())
}

/// Test `todo.tests.scenarios.empty_board_says_so`, `todo/tests/scenarios.slg:25`.
pub fn empty_board_says_so(m: &mut Machine) -> R<()> {
    crate::todo::board::list(m, None, None)?;
    crate::todo::board::stats(m)?;
    rt::assert(crate::machine::out_text(m)? == "nothing to do\n0 open, 0 done\n")?;
    Ok(())
}

/// Test `todo.tests.scenarios.list_ranks_urgent_first`, `todo/tests/scenarios.slg:31`.
pub fn list_ranks_urgent_first(m: &mut Machine) -> R<()> {
    crate::todo::board::list(m, None, None)?;
    rt::assert(
        crate::machine::out_text(m)?
            == "3 [ ] urgent !high #work\n2 [ ] plain\n1 [ ] low one !low\n",
    )?;
    Ok(())
}

/// Test `todo.tests.scenarios.list_all_and_by_tag`, `todo/tests/scenarios.slg:37`.
pub fn list_all_and_by_tag(m: &mut Machine) -> R<()> {
    crate::todo::board::list(m, Some(true), Some(Opt::Some(String::from("work"))))?;
    rt::assert(
        crate::machine::out_text(m)?
            == "3 [ ] urgent !high #work\n4 [x] finished #home #work\n",
    )?;
    Ok(())
}

/// Test `todo.tests.scenarios.done_and_reopen_move_once`, `todo/tests/scenarios.slg:43`.
pub fn done_and_reopen_move_once(m: &mut Machine) -> R<()> {
    crate::todo::board::done(m, 2)?;
    let tmp1 = rt::settle(crate::todo::board::done(m, 2))?;
    rt::expect_fail(tmp1, "AlreadyDone", vec![])?;
    crate::todo::board::reopen(m, 2)?;
    let tmp2 = rt::settle(crate::todo::board::reopen(m, 2))?;
    rt::expect_fail(tmp2, "NotDone", vec![])?;
    rt::assert(crate::machine::out_text(m)? == "2 [x] plain\n2 [ ] plain\n")?;
    Ok(())
}

/// whoever says that it is urgent, and what it is about, finds both again
///
/// Test `todo.tests.scenarios.add_keeps_what_was_said`, `todo/tests/scenarios.slg:52`.
pub fn add_keeps_what_was_said(m: &mut Machine) -> R<()> {
    crate::todo::board::add(
        m,
        "call the bank",
        Some(crate::todo::model::Priority::High),
        Some(BTreeSet::from([String::from("home")])),
    )?;
    rt::assert(
        *rt::list::map_at(&m.world.tasks, &1)?
            == crate::todo::model::Task::new(
                1,
                String::from("call the bank"),
                None,
                Some(crate::todo::model::Priority::High),
                Some(BTreeSet::from([String::from("home")])),
            )?,
    )?;
    Ok(())
}

/// Test `todo.tests.scenarios.rename_keeps_the_rest`, `todo/tests/scenarios.slg:58`.
pub fn rename_keeps_the_rest(m: &mut Machine) -> R<()> {
    crate::todo::board::rename(m, 3, "urgent, really")?;
    rt::assert(
        *rt::list::map_at(&m.world.tasks, &3)?
            == crate::todo::model::Task::new(
                3,
                String::from("urgent, really"),
                None,
                Some(crate::todo::model::Priority::High),
                Some(BTreeSet::from([String::from("work")])),
            )?,
    )?;
    rt::assert(crate::machine::out_text(m)? == "3 [ ] urgent, really !high #work\n")?;
    Ok(())
}

/// Test `todo.tests.scenarios.clear_removes_only_done`, `todo/tests/scenarios.slg:65`.
pub fn clear_removes_only_done(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(crate::todo::board::clear(m))?;
    rt::expect_value(tmp1, 1)?;
    crate::todo::board::stats(m)?;
    rt::assert(crate::machine::out_text(m)? == "cleared 1\n3 open, 0 done\n")?;
    rt::assert(!m.world.tasks.contains_key(&4))?;
    Ok(())
}

/// one letter is a title and a tag; the longest of both still fit, and one letter more does not
///
/// Test `todo.tests.scenarios.the_shortest_and_the_longest_that_fit`, `todo/tests/scenarios.slg:75`.
pub fn the_shortest_and_the_longest_that_fit(_m: &mut Machine) -> R<()> {
    rt::assert(
        crate::todo::model::is_title(&letters(1)?)?
            && crate::todo::model::is_title(&letters(200)?)?
            && !crate::todo::model::is_title(&letters(201)?)?,
    )?;
    rt::assert(
        crate::todo::model::is_tag(&letters(1)?)?
            && crate::todo::model::is_tag(&letters(32)?)?
            && !crate::todo::model::is_tag(&letters(33)?)?,
    )?;
    Ok(())
}

/// Test `todo.tests.scenarios.unknown_numbers_are_refused`, `todo/tests/scenarios.slg:81`.
pub fn unknown_numbers_are_refused(m: &mut Machine, no: Int) -> R<()> {
    rt::claim(
        crate::conform::task_no(&no)?,
        "argument `no` of todo.tests.scenarios.unknown_numbers_are_refused",
    )?;
    rt::digest::value("no", &no);
    if no <= 4 {
        return Ok(());
    }
    let tmp1 = rt::settle(crate::todo::board::done(m, no))?;
    rt::expect_fail(tmp1, "NoTask", vec![])?;
    let tmp2 = rt::settle(crate::todo::board::reopen(m, no))?;
    rt::expect_fail(tmp2, "NoTask", vec![])?;
    let tmp3 = rt::settle(crate::todo::board::rename(m, no, "x"))?;
    rt::expect_fail(tmp3, "NoTask", vec![])?;
    let tmp4 = rt::settle(crate::todo::board::remove(m, no))?;
    rt::expect_fail(tmp4, "NoTask", vec![])?;
    rt::assert(crate::machine::out_text(m)?.is_empty())?;
    Ok(())
}
