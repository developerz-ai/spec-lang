//! Module `together.terminal`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// Fn `together.terminal.here`, `together/terminal.slg:18`.
pub fn here(m: &mut Machine) -> R<crate::together::desk::Desk> {
    let tmp1 = m.world.mine.clone();
    Ok(
        match &tmp1 {
            Opt::Some(d) => d.to_owned(),
            Opt::None => return Err(rt::fail("NotOpen", vec![])),
        },
    )
}

/// two people with one number would name two characters alike, so everybody takes their own before they type
///
/// Rule `together.terminal.open`, `together/terminal.slg:23`.
///
/// One atomic step: nothing can end it after its first write.
pub fn open(m: &mut Machine, site: Int) -> R<()> {
    rt::claim(
        crate::conform::site(&site)?,
        "argument `site` of together.terminal.open",
    )?;
    if m.world.mine != Opt::None {
        return Err(rt::fail("AlreadyOpen", vec![]));
    }
    m.set_mine(Opt::Some(crate::together::desk::Desk::new(site, None, None, None)?));
    Ok(())
}

/// the one thing an editor says: at this place so many characters go, and these come
///
/// Rule `together.terminal.edit`, `together/terminal.slg:31`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn edit(m: &mut Machine, at: Int, cut: Int, add: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::count(&at)?,
                "argument `at` of together.terminal.edit",
            )?;
            rt::claim(
                crate::conform::count(&cut)?,
                "argument `cut` of together.terminal.edit",
            )?;
            let did: crate::together::desk::Did = crate::together::desk::edit(
                &here(m)?,
                at,
                cut,
                add,
            )?;
            m.set_mine(Opt::Some(did.desk.clone()));
            m.push_log(did.change.clone());
            crate::machine::out_line(m, crate::together::wire::say(&did.change)?)?;
            Ok(())
        },
    )
}

/// one's own last step back, whatever others did since
///
/// Rule `together.terminal.undo`, `together/terminal.slg:42`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn undo(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let did: crate::together::desk::Did = crate::together::desk::undo(
                &here(m)?,
            )?;
            m.set_mine(Opt::Some(did.desk.clone()));
            m.push_log(did.change.clone());
            crate::machine::out_line(m, crate::together::wire::say(&did.change)?)?;
            Ok(())
        },
    )
}

/// and forward again
///
/// Rule `together.terminal.redo`, `together/terminal.slg:53`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn redo(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let did: crate::together::desk::Did = crate::together::desk::redo(
                &here(m)?,
            )?;
            m.set_mine(Opt::Some(did.desk.clone()));
            m.push_log(did.change.clone());
            crate::machine::out_line(m, crate::together::wire::say(&did.change)?)?;
            Ok(())
        },
    )
}

/// what others printed, in any order and as often as one likes; one line that is no change refuses them all
///
/// Rule `together.terminal.hear`, `together/terminal.slg:64`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn hear(m: &mut Machine, lines: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            for line in rt::text::split(lines, "\n")? {
                if !line.is_empty() {
                    let c: crate::together::model::Change = crate::together::wire::heard(
                        &line,
                    )?;
                    if rt::int::count(
                        crate::together::desk::lacks(
                                &here(m)?,
                                std::slice::from_ref(&c),
                            )?
                            .len(),
                    ) > 0
                    {
                        m.push_log(c.clone());
                    }
                    let tmp1 = Opt::Some(crate::together::desk::hear(&here(m)?, &c)?);
                    m.set_mine(tmp1);
                }
            }
            Ok(())
        },
    )
}

/// everything heard so far, for somebody who missed it
///
/// Rule `together.terminal.say`, `together/terminal.slg:78`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn say(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if m.world.mine == Opt::None {
                return Err(rt::fail("NotOpen", vec![]));
            }
            let mut tmp1 = 0;
            while let Some(c) = m.world.log.get(tmp1).cloned() {
                tmp1 += 1;
                crate::machine::out_line(m, crate::together::wire::say(&c)?)?;
            }
            Ok(())
        },
    )
}

/// the text as this person reads it
///
/// Rule `together.terminal.show`, `together/terminal.slg:86`.
///
/// One atomic step: nothing can end it after its first write.
pub fn show(m: &mut Machine) -> R<()> {
    let tmp1 = crate::together::shared::text(&here(m)?.text)?;
    crate::machine::out_line(m, tmp1)?;
    Ok(())
}

/// a whole history at once, by itself: how the vectors are judged
///
/// Rule `together.terminal.play`, `together/terminal.slg:94`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn play(m: &mut Machine, told: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            for line in crate::together::story::play(told)? {
                crate::machine::out_line(m, line)?;
            }
            Ok(())
        },
    )
}

/// Test `together.terminal.two_people_type_at_once`, `together/terminal.slg:102`.
pub fn two_people_type_at_once(m: &mut Machine) -> R<()> {
    open(m, 1)?;
    edit(m, 0, 0, "milk")?;
    let tmp1 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp1, String::from("1.1 edit - - - milk\n"))?;
    hear(m, "2.1 edit - - - eggs\n")?;
    show(m)?;
    let tmp2 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp2, String::from("1.1 edit - - - milk\nmilkeggs\n"))?;
    undo(m)?;
    show(m)?;
    let tmp3 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(
        tmp3,
        String::from("1.1 edit - - - milk\nmilkeggs\n1.2 undo 1\neggs\n"),
    )?;
    Ok(())
}

/// whoever missed something is told all of it, and what this person did themselves is most of it
///
/// Test `together.terminal.what_one_did_can_be_said_again`, `together/terminal.slg:114`.
pub fn what_one_did_can_be_said_again(m: &mut Machine) -> R<()> {
    open(m, 1)?;
    edit(m, 0, 0, "ab")?;
    undo(m)?;
    redo(m)?;
    let told: String = crate::machine::out_text(m)?;
    rt::assert(told == "1.1 edit - - - ab\n1.2 undo 1\n1.3 redo 1\n")?;
    say(m)?;
    show(m)?;
    let tmp1 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp1, format!("{}{}ab\n", told, told))?;
    Ok(())
}

/// Test `together.terminal.a_history_is_told_and_read`, `together/terminal.slg:127`.
pub fn a_history_is_told_and_read(m: &mut Machine) -> R<()> {
    play(m, "1 edits 0 0 milk\n2 hears 1\n2 edits 4 0 y\n2 reads")?;
    let tmp1 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp1, String::from("milky\n"))?;
    Ok(())
}

/// Test `together.terminal.nobody_types_without_a_number`, `together/terminal.slg:132`.
pub fn nobody_types_without_a_number(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(edit(m, 0, 0, "a"))?;
    rt::expect_fail(tmp1, "NotOpen", vec![])?;
    let tmp2 = rt::settle(say(m))?;
    rt::expect_fail(tmp2, "NotOpen", vec![])?;
    open(m, 1)?;
    let tmp3 = rt::settle(open(m, 2))?;
    rt::expect_fail(tmp3, "AlreadyOpen", vec![])?;
    Ok(())
}

/// Test `together.terminal.a_line_that_is_no_change_refuses_all`, `together/terminal.slg:139`.
pub fn a_line_that_is_no_change_refuses_all(m: &mut Machine) -> R<()> {
    open(m, 1)?;
    let tmp1 = rt::settle(hear(m, "2.1 edit - - - a\nhello"))?;
    rt::expect_fail(tmp1, "NotAChange", vec![])?;
    show(m)?;
    let tmp2 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp2, String::from("\n"))?;
    Ok(())
}

/// Test `together.terminal.what_is_said_can_be_passed_on`, `together/terminal.slg:146`.
pub fn what_is_said_can_be_passed_on(m: &mut Machine) -> R<()> {
    open(m, 3)?;
    hear(m, "1.2 edit 1.1.0 - - b\n2.1 edit - - - c\n")?;
    hear(m, "1.1 edit - - - a\n1.2 edit 1.1.0 - - b")?;
    show(m)?;
    say(m)?;
    let tmp1 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(
        tmp1,
        String::from("abc\n1.2 edit 1.1.0 - - b\n2.1 edit - - - c\n1.1 edit - - - a\n"),
    )?;
    Ok(())
}

/// a letter that was typed behind another one shows when that one is there, whoever typed it
///
/// Test `together.terminal.a_change_waits_for_what_it_speaks_of`, `together/terminal.slg:155`.
pub fn a_change_waits_for_what_it_speaks_of(m: &mut Machine) -> R<()> {
    open(m, 3)?;
    hear(m, "2.1 edit 1.1.0 - - b")?;
    show(m)?;
    hear(m, "1.1 edit - - - a")?;
    show(m)?;
    let tmp1 = rt::settle(crate::machine::out_text(m))?;
    rt::expect_value(tmp1, String::from("\nab\n"))?;
    Ok(())
}
