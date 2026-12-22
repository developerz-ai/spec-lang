//! Module `together.wire`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;

/// Constant `together.wire.digits`, `together/wire.slg:16`.
pub fn digits() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("0"),
                    String::from("1"),
                    String::from("2"),
                    String::from("3"),
                    String::from("4"),
                    String::from("5"),
                    String::from("6"),
                    String::from("7"),
                    String::from("8"),
                    String::from("9"),
                ],
            )
        },
    )
}

/// a line ends where the change ends, so what would end it early is written another way
///
/// Fn `together.wire.on_one_line`, `together/wire.slg:18`.
pub fn on_one_line(t: &str) -> R<String> {
    rt::text::replace(
        &rt::text::replace(&rt::text::replace(t, "\\", "\\\\")?, "\n", "\\n")?,
        "\r",
        "\\r",
    )
}

/// what `on_one_line` was given
///
/// Fn `together.wire.as_typed`, `together/wire.slg:23`.
pub fn as_typed(t: &str) -> R<String> {
    Ok(
        rt::list::map(
                &rt::text::split(t, "\\\\")?,
                |it: &String| -> R<String> {
                    rt::text::replace(&rt::text::replace(it, "\\n", "\n")?, "\\r", "\r")
                },
            )?
            .join("\\"),
    )
}

/// Fn `together.wire.name_text`, `together/wire.slg:28`.
pub fn name_text(n: &crate::together::model::Name) -> R<String> {
    Ok(format!("{}.{}", n.by.show(), n.no.show()))
}

/// Fn `together.wire.key_text`, `together/wire.slg:30`.
pub fn key_text(k: &crate::together::model::Key) -> R<String> {
    Ok(format!("{}.{}", name_text(&k.of)?, k.nth.show()))
}

/// Fn `together.wire.end_text`, `together/wire.slg:32`.
pub fn end_text(k: &Opt<crate::together::model::Key>) -> R<String> {
    Ok(
        match k {
            Opt::Some(tmp1) => {
                let key = (*tmp1).clone();
                key_text(&key)?
            }
            Opt::None => String::from("-"),
        },
    )
}

/// Fn `together.wire.keys_text`, `together/wire.slg:37`.
pub fn keys_text(ks: &[crate::together::model::Key]) -> R<String> {
    Ok(
        if rt::int::count(ks.len()) == 0 {
            String::from("-")
        } else {
            rt::list::map(
                    ks,
                    |it: &crate::together::model::Key| -> R<String> { key_text(it) },
                )?
                .join(",")
        },
    )
}

/// the change as everybody writes it
///
/// Fn `together.wire.say`, `together/wire.slg:39`.
pub fn say(c: &crate::together::model::Change) -> R<String> {
    Ok(
        match &c.act {
            crate::together::model::Act::Edit {
                erased: tmp1,
                typed: tmp2,
                after: tmp3,
                before: tmp4,
                ..
            } => {
                let erased = (*tmp1).clone();
                let typed = (*tmp2).clone();
                let after = (*tmp3).clone();
                let before = (*tmp4).clone();
                format!(
                    "{} edit {} {} {} {}",
                    name_text(&c.name)?,
                    end_text(&after)?,
                    end_text(&before)?,
                    keys_text(&erased)?,
                    on_one_line(&typed)?,
                )
            }
            crate::together::model::Act::Undo { no: tmp5, .. } => {
                let no = *tmp5;
                format!("{} undo {}", name_text(&c.name)?, no.show())
            }
            crate::together::model::Act::Redo { no: tmp6, .. } => {
                let no = *tmp6;
                format!("{} redo {}", name_text(&c.name)?, no.show())
            }
        },
    )
}

/// Fn `together.wire.number`, `together/wire.slg:62`.
pub fn number(t: &str) -> R<Int> {
    let mut n: Int = 0;
    if t.is_empty() {
        return Err(rt::fail("NotAChange", vec![]));
    }
    for c in crate::together::shared::chars(t)? {
        let digit: Int = match rt::handled(
            rt::catch(|| rt::list::position(
                digits()?,
                |it: &String| -> R<bool> { Ok(*it == c) },
            )),
        )? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("NotAChange", vec![])),
        };
        n = rt::int::add(rt::int::mul(n, 10)?, digit)?;
    }
    Ok(n)
}

/// sites and changes are counted from 1
///
/// Fn `together.wire.counted`, `together/wire.slg:79`.
pub fn counted(t: &str) -> R<Int> {
    let n: Int = number(t)?;
    if n < 1 {
        return Err(rt::fail("NotAChange", vec![]));
    }
    Ok(n)
}

/// Fn `together.wire.name_of`, `together/wire.slg:87`.
pub fn name_of(parts: &[String]) -> R<crate::together::model::Name> {
    crate::together::model::Name::new(
        counted(rt::list::at(parts, 0)?)?,
        counted(rt::list::at(parts, 1)?)?,
    )
}

/// Fn `together.wire.key_of`, `together/wire.slg:89`.
pub fn key_of(t: &str) -> R<crate::together::model::Key> {
    let parts: Vec<String> = rt::text::split(t, ".")?;
    crate::together::model::Key::new(name_of(&parts)?, number(rt::list::at(&parts, 2)?)?)
}

/// Fn `together.wire.end_of`, `together/wire.slg:94`.
pub fn end_of(t: &str) -> R<Opt<crate::together::model::Key>> {
    Ok(if t == "-" { Opt::None } else { Opt::Some(key_of(t)?) })
}

/// Fn `together.wire.keys_of`, `together/wire.slg:96`.
pub fn keys_of(t: &str) -> R<Vec<crate::together::model::Key>> {
    Ok(
        if t == "-" {
            Vec::<crate::together::model::Key>::new()
        } else {
            rt::list::map(
                &rt::text::split(t, ",")?,
                |it: &String| -> R<crate::together::model::Key> { key_of(it) },
            )?
        },
    )
}

/// Fn `together.wire.act_of`, `together/wire.slg:98`.
pub fn act_of(word: &str, rest: &[String]) -> R<crate::together::model::Act> {
    if word == "undo" {
        return crate::together::model::Act::new_undo(counted(rt::list::at(rest, 0)?)?);
    }
    if word == "redo" {
        return crate::together::model::Act::new_redo(counted(rt::list::at(rest, 0)?)?);
    }
    if word != "edit" {
        return Err(rt::fail("NotAChange", vec![]));
    }
    Ok(crate::together::model::Act::Edit {
        erased: keys_of(rt::list::at(rest, 2)?)?,
        typed: as_typed(&rt::list::drop(rest, 3)?.join(" "))?,
        after: end_of(rt::list::at(rest, 0)?)?,
        before: end_of(rt::list::at(rest, 1)?)?,
    })
}

/// a line that is no change, or one that `say` would have written differently, is refused whole
///
/// Fn `together.wire.heard`, `together/wire.slg:110`.
pub fn heard(line: &str) -> R<crate::together::model::Change> {
    let words: Vec<String> = rt::text::split(line, " ")?;
    let c: crate::together::model::Change = match rt::handled(
        rt::catch(|| Ok(crate::together::model::Change {
            name: name_of(&rt::text::split(rt::list::at(&words, 0)?, ".")?)?,
            act: act_of(rt::list::at(&words, 1)?, &rt::list::drop(&words, 2)?)?,
        })),
    )? {
        Some(x) => x,
        None => return Err(rt::fail("NotAChange", vec![])),
    };
    if say(&c)? != *line {
        return Err(rt::fail("NotAChange", vec![]));
    }
    Ok(c.clone())
}

/// what one program writes another reads, whatever was typed
///
/// Test `together.wire.what_is_said_is_heard`, `together/wire.slg:132`.
pub fn what_is_said_is_heard(
    _m: &mut Machine,
    c: crate::together::model::Change,
) -> R<()> {
    rt::digest::value("c", &c);
    rt::assert(heard(&say(&c)?)? == c)?;
    Ok(())
}

/// one change is one line
///
/// Test `together.wire.a_change_is_one_line`, `together/wire.slg:137`.
pub fn a_change_is_one_line(
    _m: &mut Machine,
    c: crate::together::model::Change,
) -> R<()> {
    rt::digest::value("c", &c);
    rt::assert((!say(&c)?.contains("\n")) && (!say(&c)?.contains("\r")))?;
    Ok(())
}
