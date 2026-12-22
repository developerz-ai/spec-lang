//! Module `together.room`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R};
use crate::machine::Machine;

/// three people have every history in which two write and one hears of it in another order
///
/// Type `together.room.Seat`, `together/room.slg:11`.
/// Checked against `1..=3` wherever a value of it is given.
pub type Seat = Int;

/// near enough to the start that people get into each other's way
///
/// Type `together.room.Place`, `together/room.slg:14`.
/// Checked against `0..=9` wherever a value of it is given.
pub type Place = Int;

/// less is erased than typed, or there is nothing left to disagree about
///
/// Type `together.room.Cut`, `together/room.slg:17`.
/// Checked against `0..=2` wherever a value of it is given.
pub type Cut = Int;

/// a few letters at once: long texts take time and show nothing more
///
/// Type `together.room.Few`, `together/room.slg:20`.
/// Checked against `Text where self.size <= 2` wherever a value of it is given.
pub type Few = String;

/// The claim `self.size <= 2`.
pub fn few_holds(self_: &str) -> R<bool> {
    Ok(rt::text::size(self_) <= 2)
}

/// in seven changes people get into each other's way in every manner there is; what is left of a trace brings them round
///
/// Constant `together.room.ENOUGH`, `together/room.slg:26`.
pub const ENOUGH: Int = 7;

/// somebody who has done nothing and heard nothing yet
///
/// Fn `together.room.desk_of`, `together/room.slg:29`.
pub fn desk_of(m: &mut Machine, who: Int) -> R<crate::together::desk::Desk> {
    rt::claim(crate::conform::seat(&who)?, "argument `who` of together.room.desk_of")?;
    Ok(
        match rt::handled(
            rt::catch(|| Ok(rt::list::map_at(&m.world.desks, &who)?.to_owned())),
        )? {
            Some(x) => x,
            None => crate::together::desk::Desk::new(who, None, None, None)?,
        },
    )
}

/// on their way to somebody: made by others, and not there yet
///
/// Fn `together.room.coming`, `together/room.slg:32`.
pub fn coming(m: &mut Machine, to: Int) -> R<Vec<crate::together::model::Change>> {
    rt::claim(crate::conform::seat(&to)?, "argument `to` of together.room.coming")?;
    let tmp1 = desk_of(m, to)?;
    crate::together::desk::lacks(&tmp1, &m.world.sent)
}

/// made by anybody, and there already
///
/// Fn `together.room.come`, `together/room.slg:35`.
pub fn come(m: &mut Machine, to: Int) -> R<Vec<crate::together::model::Change>> {
    rt::claim(crate::conform::seat(&to)?, "argument `to` of together.room.come")?;
    let left: Vec<crate::together::model::Change> = coming(m, to)?;
    rt::list::filter(
        &m.world.sent,
        |it: &crate::together::model::Change| -> R<bool> { Ok(!left.contains(it)) },
    )
}

/// what a person does shows at once, and the others hear of it when the network likes; past the end of the text the places start again, so that every call is an edit
///
/// Rule `together.room.edit`, `together/room.slg:41`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn edit(m: &mut Machine, who: Int, at: Int, cut: Int, add: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::seat(&who)?,
                "argument `who` of together.room.edit",
            )?;
            rt::claim(
                crate::conform::place(&at)?,
                "argument `at` of together.room.edit",
            )?;
            rt::claim(
                crate::conform::cut(&cut)?,
                "argument `cut` of together.room.edit",
            )?;
            rt::claim(
                crate::conform::few(add)?,
                "argument `add` of together.room.edit",
            )?;
            if !(rt::int::count(m.world.sent.len()) < ENOUGH) {
                return Err(rt::fail("Enough", Vec::new()));
            }
            let d: crate::together::desk::Desk = desk_of(m, who)?;
            let size: Int = rt::int::count(
                crate::together::shared::shown(&d.text)?.len(),
            );
            let from: Int = rt::int::modulo(at, rt::int::add(size, 1)?)?;
            let did: crate::together::desk::Did = crate::together::desk::edit(
                &d,
                from,
                cut.min(rt::int::sub(size, from)?),
                add,
            )?;
            let tmp1 = did.desk.clone();
            rt::claim(crate::conform::seat(&who)?, "a write to together.room.desks")?;
            m.set_desks_at(who, tmp1);
            let tmp2 = did.change.clone();
            m.push_sent(tmp2);
            Ok(())
        },
    )
}

/// one's own last step back, and nobody else's
///
/// Rule `together.room.undo`, `together/room.slg:53`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn undo(m: &mut Machine, who: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::seat(&who)?,
                "argument `who` of together.room.undo",
            )?;
            if !(rt::int::count(m.world.sent.len()) < ENOUGH) {
                return Err(rt::fail("Enough", Vec::new()));
            }
            let did: crate::together::desk::Did = crate::together::desk::undo(
                &desk_of(m, who)?,
            )?;
            let tmp1 = did.desk.clone();
            rt::claim(crate::conform::seat(&who)?, "a write to together.room.desks")?;
            m.set_desks_at(who, tmp1);
            let tmp2 = did.change.clone();
            m.push_sent(tmp2);
            Ok(())
        },
    )
}

/// and forward again
///
/// Rule `together.room.redo`, `together/room.slg:62`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn redo(m: &mut Machine, who: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::seat(&who)?,
                "argument `who` of together.room.redo",
            )?;
            if !(rt::int::count(m.world.sent.len()) < ENOUGH) {
                return Err(rt::fail("Enough", Vec::new()));
            }
            let did: crate::together::desk::Did = crate::together::desk::redo(
                &desk_of(m, who)?,
            )?;
            let tmp1 = did.desk.clone();
            rt::claim(crate::conform::seat(&who)?, "a write to together.room.desks")?;
            m.set_desks_at(who, tmp1);
            let tmp2 = did.change.clone();
            m.push_sent(tmp2);
            Ok(())
        },
    )
}

/// one change comes, any of those on their way
///
/// Rule `together.room.bring`, `together/room.slg:71`.
///
/// One atomic step: nothing can end it after its first write.
pub fn bring(m: &mut Machine, to: Int, nth: Int) -> R<()> {
    rt::claim(crate::conform::seat(&to)?, "argument `to` of together.room.bring")?;
    rt::claim(crate::conform::place(&nth)?, "argument `nth` of together.room.bring")?;
    rt::guard(
        rt::catch(|| Ok(rt::int::count(coming(m, to)?.len()) > 0)),
        "NothingComes",
    )?;
    let some: Vec<crate::together::model::Change> = coming(m, to)?;
    let tmp1 = crate::together::desk::hear(
        &desk_of(m, to)?,
        rt::list::at(&some, rt::int::modulo(nth, rt::int::count(some.len()))?)?,
    )?;
    rt::claim(crate::conform::seat(&to)?, "a write to together.room.desks")?;
    m.set_desks_at(to, tmp1);
    Ok(())
}

/// a change comes once more, to somebody who has it
///
/// Rule `together.room.bring_again`, `together/room.slg:79`.
///
/// One atomic step: nothing can end it after its first write.
pub fn bring_again(m: &mut Machine, to: Int, nth: Int) -> R<()> {
    rt::claim(crate::conform::seat(&to)?, "argument `to` of together.room.bring_again")?;
    rt::claim(
        crate::conform::place(&nth)?,
        "argument `nth` of together.room.bring_again",
    )?;
    rt::guard(rt::catch(|| Ok(rt::int::count(come(m, to)?.len()) > 0)), "NothingCame")?;
    let some: Vec<crate::together::model::Change> = come(m, to)?;
    let tmp1 = crate::together::desk::hear(
        &desk_of(m, to)?,
        rt::list::at(&some, rt::int::modulo(nth, rt::int::count(some.len()))?)?,
    )?;
    rt::claim(crate::conform::seat(&to)?, "a write to together.room.desks")?;
    m.set_desks_at(to, tmp1);
    Ok(())
}

/// a line that was cut is there again: all that was held back comes, and the last of it first
///
/// Rule `together.room.bring_all`, `together/room.slg:87`.
///
/// One atomic step: nothing can end it after its first write.
pub fn bring_all(m: &mut Machine, to: Int) -> R<()> {
    rt::claim(crate::conform::seat(&to)?, "argument `to` of together.room.bring_all")?;
    let tmp1 = rt::list::reversed(&coming(m, to)?);
    let tmp2 = rt::list::fold(
        &tmp1,
        desk_of(m, to)?,
        |
            d: crate::together::desk::Desk,
            c: &crate::together::model::Change,
        | -> R<crate::together::desk::Desk> { crate::together::desk::hear(&d, c) },
    )?;
    rt::claim(crate::conform::seat(&to)?, "a write to together.room.desks")?;
    m.set_desks_at(to, tmp2);
    Ok(())
}
