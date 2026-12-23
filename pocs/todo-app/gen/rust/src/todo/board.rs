//! Module `todo.board`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `todo.board.has_tag`, `todo/board.slg:16`.
pub fn has_tag(t: crate::todo::model::Task, tag: Opt<String>) -> R<bool> {
    rt::claim(
        crate::conform::option_tag(&tag)?,
        "argument `tag` of todo.board.has_tag",
    )?;
    Ok(
        match &tag {
            Opt::None => true,
            Opt::Some(tmp1) => {
                let x = (*tmp1).clone();
                t.tags.contains(&x)
            }
        },
    )
}

/// a number is never reused, so an old note that says 'task 3' never names a new task
///
/// Rule `todo.board.add`, `todo/board.slg:21`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn add(
    m: &mut Machine,
    title: String,
    priority: Option<crate::todo::model::Priority>,
    tags: Option<BTreeSet<String>>,
) -> R<Int> {
    rt::undo::atomic(
        m,
        |m| {
            let priority = match priority {
                Some(v) => v,
                None => crate::todo::model::Priority::Normal,
            };
            let tags = tags.unwrap_or_default();
            rt::claim(
                crate::conform::title(&title)?,
                "argument `title` of todo.board.add",
            )?;
            rt::claim(
                crate::conform::set_tag(&tags)?,
                "argument `tags` of todo.board.add",
            )?;
            let result: Int = {
                let no: Int = m.world.next_no;
                let tmp1 = crate::todo::model::Task::new(
                    no,
                    title.clone(),
                    None,
                    Some(priority.clone()),
                    Some(tags.clone()),
                )?;
                rt::claim(crate::conform::task_no(&no)?, "a write to todo.board.tasks")?;
                m.set_tasks_at(no, tmp1);
                let tmp2 = rt::int::add(no, 1)?;
                rt::claim(
                    crate::conform::task_no(&tmp2)?,
                    "a write to todo.board.next_no",
                )?;
                m.set_next_no(tmp2);
                crate::machine::out_line(m, format!("added {}", no.show()))?;
                no
            };
            rt::claim(
                crate::conform::task_no(&result)?,
                "the result of todo.board.add",
            )?;
            Ok(result)
        },
    )
}

/// open work first; finished work only when asked for
///
/// Rule `todo.board.list`, `todo/board.slg:32`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn list(m: &mut Machine, all: Option<bool>, tag: Option<Opt<String>>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let all = all.unwrap_or_default();
            let tag = tag.unwrap_or_default();
            rt::claim(
                crate::conform::option_tag(&tag)?,
                "argument `tag` of todo.board.list",
            )?;
            let shown: Vec<crate::todo::model::Task> = rt::list::sort_by(
                &rt::list::filter(
                    &m.world.tasks.values().cloned().collect::<Vec<_>>(),
                    |t: crate::todo::model::Task| -> R<bool> {
                        Ok(
                            (all || (t.status == crate::todo::model::Status::Open))
                                && has_tag(t.clone(), tag.clone())?,
                        )
                    },
                )?,
                |t: crate::todo::model::Task| -> R<(Int, Int)> {
                    crate::todo::render::rank(t.clone())
                },
                false,
            )?;
            if rt::int::count(shown.len()) == 0 {
                crate::machine::out_line(m, String::from("nothing to do"))?;
                return Ok(());
            }
            for t in shown.clone() {
                crate::machine::out_line(m, crate::todo::render::line(t.clone())?)?;
            }
            Ok(())
        },
    )
}

/// finishing is one step, and only open work can finish
///
/// Rule `todo.board.done`, `todo/board.slg:45`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn done(m: &mut Machine, no: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::task_no(&no)?,
                "argument `no` of todo.board.done",
            )?;
            if !m.world.tasks.contains_key(&no) {
                return Err(rt::fail("NoTask", Vec::new()));
            }
            rt::guard(
                rt::catch(|| Ok(
                    rt::list::map_at(&m.world.tasks, &no)?.status
                        == crate::todo::model::Status::Open,
                )),
                "AlreadyDone",
            )?;
            m.set_tasks_at_status(no, crate::todo::model::Status::Done)?;
            let tmp1 = crate::todo::render::line(
                rt::list::map_at(&m.world.tasks, &no)?,
            )?;
            crate::machine::out_line(m, tmp1)?;
            Ok(())
        },
    )
}

/// a mistaken done is undone, not re-added under a new number
///
/// Rule `todo.board.reopen`, `todo/board.slg:54`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn reopen(m: &mut Machine, no: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::task_no(&no)?,
                "argument `no` of todo.board.reopen",
            )?;
            if !m.world.tasks.contains_key(&no) {
                return Err(rt::fail("NoTask", Vec::new()));
            }
            rt::guard(
                rt::catch(|| Ok(
                    rt::list::map_at(&m.world.tasks, &no)?.status
                        == crate::todo::model::Status::Done,
                )),
                "NotDone",
            )?;
            m.set_tasks_at_status(no, crate::todo::model::Status::Open)?;
            let tmp1 = crate::todo::render::line(
                rt::list::map_at(&m.world.tasks, &no)?,
            )?;
            crate::machine::out_line(m, tmp1)?;
            Ok(())
        },
    )
}

/// a title changes without losing its number, status or tags
///
/// Rule `todo.board.rename`, `todo/board.slg:63`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn rename(m: &mut Machine, no: Int, title: String) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::task_no(&no)?,
                "argument `no` of todo.board.rename",
            )?;
            rt::claim(
                crate::conform::title(&title)?,
                "argument `title` of todo.board.rename",
            )?;
            if !m.world.tasks.contains_key(&no) {
                return Err(rt::fail("NoTask", Vec::new()));
            }
            let tmp1 = title.clone();
            rt::claim(crate::conform::title(&tmp1)?, "a write to todo.board.tasks")?;
            m.set_tasks_at_title(no, tmp1)?;
            let tmp2 = crate::todo::render::line(
                rt::list::map_at(&m.world.tasks, &no)?,
            )?;
            crate::machine::out_line(m, tmp2)?;
            Ok(())
        },
    )
}

/// removing frees nothing: the number stays used
///
/// Rule `todo.board.remove`, `todo/board.slg:72`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn remove(m: &mut Machine, no: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::task_no(&no)?,
                "argument `no` of todo.board.remove",
            )?;
            if !m.world.tasks.contains_key(&no) {
                return Err(rt::fail("NoTask", Vec::new()));
            }
            m.remove_tasks(no);
            crate::machine::out_line(m, format!("removed {}", no.show()))?;
            Ok(())
        },
    )
}

/// finished work leaves the list in one step
///
/// Rule `todo.board.clear`, `todo/board.slg:81`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn clear(m: &mut Machine) -> R<Int> {
    rt::undo::atomic(
        m,
        |m| {
            let gone: Vec<crate::todo::model::Task> = rt::list::filter(
                &m.world.tasks.values().cloned().collect::<Vec<_>>(),
                |it: crate::todo::model::Task| -> R<bool> {
                    Ok(it.status == crate::todo::model::Status::Done)
                },
            )?;
            for t in gone.clone() {
                m.remove_tasks(t.no);
            }
            crate::machine::out_line(
                m,
                format!("cleared {}", rt::int::count(gone.len()).show()),
            )?;
            Ok(rt::int::count(gone.len()))
        },
    )
}

/// a count at a glance, without listing
///
/// Rule `todo.board.stats`, `todo/board.slg:91`.
///
/// One atomic step: nothing can end it after its first write.
pub fn stats(m: &mut Machine) -> R<()> {
    let open: Int = rt::int::count(
        rt::list::filter(
                &m.world.tasks.values().cloned().collect::<Vec<_>>(),
                |it: crate::todo::model::Task| -> R<bool> {
                    Ok(it.status == crate::todo::model::Status::Open)
                },
            )?
            .len(),
    );
    let tmp1 = open.show();
    let tmp2 = format!(
        "{} open, {} done",
        tmp1,
        rt::int::sub(rt::int::count(m.world.tasks.len()), open)?.show(),
    );
    crate::machine::out_line(m, tmp2)?;
    Ok(())
}

/// a named start world for tests in other modules: three open tasks, one done
///
/// Test `todo.board.three_open_one_done`, `todo/board.slg:99`.
pub fn three_open_one_done(_m: &mut Machine) -> R<()> {
    Ok(())
}
