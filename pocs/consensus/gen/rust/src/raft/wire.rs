//! Module `raft.wire`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `raft.wire.written`, `raft/wire.slg:11`.
pub fn written(m_: &crate::raft::model::Message) -> R<String> {
    Ok(
        format!(
            "{} {} {} {}",
            m_.from.show(),
            m_.to.show(),
            m_.term.show(),
            said(&m_.says)?,
        ),
    )
}

/// Fn `raft.wire.said`, `raft/wire.slg:32`.
pub fn said(says: &crate::raft::model::Says) -> R<String> {
    Ok(
        match says {
            crate::raft::model::Says::AskVote { last, .. } => {
                format!("ask {} {}", last.term.show(), last.index.show())
            }
            crate::raft::model::Says::Vote { yes, .. } => {
                if *yes { String::from("yes") } else { String::from("no") }
            }
            crate::raft::model::Says::Append { after, entries, commit, .. } => {
                let shown: String = rt::list::map(
                        entries,
                        |e: &crate::raft::model::Entry| -> R<String> {
                            Ok(format!(" {}", entry(e)?))
                        },
                    )?
                    .join("");
                format!(
                    "append {} {} {}{}",
                    after.term.show(),
                    after.index.show(),
                    commit.show(),
                    shown,
                )
            }
            crate::raft::model::Says::Appended { upto, .. } => {
                match upto {
                    Opt::Some(i) => format!("upto {}", i.show()),
                    Opt::None => String::from("lacks"),
                }
            }
        },
    )
}

/// Fn `raft.wire.entry`, `raft/wire.slg:45`.
pub fn entry(e: &crate::raft::model::Entry) -> R<String> {
    Ok(
        match &e.what {
            crate::raft::model::What::Put { value, .. } => {
                format!("{}:{}", e.term.show(), value.show())
            }
            crate::raft::model::What::Cluster { of, .. } => {
                let all: String = rt::list::map(
                        &of.iter().cloned().collect::<Vec<_>>(),
                        |&n: &Int| -> R<String> { Ok(n.show()) },
                    )?
                    .join(",");
                format!("{}={}", e.term.show(), all)
            }
        },
    )
}

/// only a line that `written` makes is a message: whatever else is read here would be written another way
///
/// Fn `raft.wire.read`, `raft/wire.slg:53`.
pub fn read(line: &str) -> R<crate::raft::model::Message> {
    let m_: crate::raft::model::Message = match rt::handled(
        rt::catch(|| parsed(&rt::text::split(line, " ")?)),
    )? {
        Some(x) => x,
        None => return Err(rt::fail("NotAMessage", vec![])),
    };
    if written(&m_)? != *line {
        return Err(rt::fail("NotAMessage", vec![]));
    }
    Ok(m_.clone())
}

/// Fn `raft.wire.parsed`, `raft/wire.slg:74`.
pub fn parsed(words: &[String]) -> R<crate::raft::model::Message> {
    crate::raft::model::Message::new(
        server_of(rt::list::at(words, 0)?)?,
        server_of(rt::list::at(words, 1)?)?,
        number_of(rt::list::at(words, 2)?)?,
        heard(rt::list::at(words, 3)?, &rt::list::drop(words, 4)?)?,
    )
}

/// Fn `raft.wire.heard`, `raft/wire.slg:81`.
pub fn heard(verb: &str, rest: &[String]) -> R<crate::raft::model::Says> {
    Ok(
        if verb == "ask" {
            crate::raft::model::Says::AskVote {
                last: place_of(rest)?,
            }
        } else if verb == "yes" {
            crate::raft::model::Says::Vote {
                yes: true,
            }
        } else if verb == "no" {
            crate::raft::model::Says::Vote {
                yes: false,
            }
        } else if verb == "append" {
            crate::raft::model::Says::new_append(
                place_of(rest)?,
                rt::list::map(
                    &rt::list::drop(rest, 3)?,
                    |it: &String| -> R<crate::raft::model::Entry> { entry_of(it) },
                )?,
                number_of(rt::list::at(rest, 2)?)?,
            )?
        } else if verb == "upto" {
            crate::raft::model::Says::new_appended(
                Opt::Some(number_of(rt::list::at(rest, 0)?)?),
            )?
        } else if verb == "lacks" {
            crate::raft::model::Says::new_appended(Opt::None)?
        } else {
            return Err(rt::fail("NotAMessage", vec![]))
        },
    )
}

/// Fn `raft.wire.place_of`, `raft/wire.slg:92`.
pub fn place_of(words: &[String]) -> R<crate::raft::model::Place> {
    crate::raft::model::Place::new(
        number_of(rt::list::at(words, 0)?)?,
        number_of(rt::list::at(words, 1)?)?,
    )
}

/// Fn `raft.wire.entry_of`, `raft/wire.slg:94`.
pub fn entry_of(word: &str) -> R<crate::raft::model::Entry> {
    let put: Vec<String> = rt::text::split(word, ":")?;
    if rt::int::count(put.len()) == 2 {
        return crate::raft::model::Entry::new(
            number_of(rt::list::at(&put, 0)?)?,
            crate::raft::model::What::new_put(value_in(rt::list::at(&put, 1)?)?)?,
        );
    }
    let parts: Vec<String> = rt::text::split(word, "=")?;
    let mut of: BTreeSet<Int> = BTreeSet::<Int>::new();
    rt::claim(crate::conform::set_server_no(&of)?, "`of`")?;
    for one in rt::text::split(rt::list::at(&parts, 1)?, ",")? {
        let tmp1 = server_of(&one)?;
        rt::claim(crate::conform::server_no(&tmp1)?, "a write to of")?;
        of.insert(tmp1);
    }
    crate::raft::model::Entry::new(
        number_of(rt::list::at(&parts, 0)?)?,
        crate::raft::model::What::new_cluster(of.clone())?,
    )
}

/// every target counts exactly this far, and no cluster lives to see a term of more digits
///
/// Fn `raft.wire.number_of`, `raft/wire.slg:103`.
pub fn number_of(t: &str) -> R<Int> {
    if rt::text::size(t) > 30
        || (!rt::list::all(
            &rt::text::bytes(t),
            |&it: &Int| -> R<bool> { Ok((48..=57).contains(&it)) },
        )?)
    {
        return Err(rt::fail("NotAMessage", vec![]));
    }
    rt::list::fold(
        &rt::text::bytes(t),
        0,
        |n: Int, &digit: &Int| -> R<Int> {
            rt::int::sub(rt::int::add(rt::int::mul(n, 10)?, digit)?, 48)
        },
    )
}

/// Fn `raft.wire.server_of`, `raft/wire.slg:109`.
pub fn server_of(t: &str) -> R<Int> {
    let result: Int = {
        let n: Int = number_of(t)?;
        if !(1..=5).contains(&n) {
            return Err(rt::fail("NotAMessage", vec![]));
        }
        n
    };
    rt::claim(crate::conform::server_no(&result)?, "the result of raft.wire.server_of")?;
    Ok(result)
}

/// Fn `raft.wire.value_in`, `raft/wire.slg:115`.
pub fn value_in(t: &str) -> R<Int> {
    let result: Int = {
        let n: Int = number_of(t)?;
        if n > 9 {
            return Err(rt::fail("NotAMessage", vec![]));
        }
        n
    };
    rt::claim(crate::conform::value(&result)?, "the result of raft.wire.value_in")?;
    Ok(result)
}

/// what is sent is what is heard
///
/// Test `raft.wire.every_message_comes_back`, `raft/wire.slg:121`.
pub fn every_message_comes_back(
    _m: &mut Machine,
    m_: crate::raft::model::Message,
) -> R<()> {
    rt::digest::value("m", &m_);
    let tmp1 = rt::settle(rt::catch(|| read(&written(&m_)?)))?;
    rt::expect_value(tmp1, m_.clone())?;
    Ok(())
}

/// a line from anywhere is a message or is refused; it never stops a server
///
/// Test `raft.wire.any_line_is_answered`, `raft/wire.slg:126`.
pub fn any_line_is_answered(
    _m: &mut Machine,
    m_: crate::raft::model::Message,
    at: Int,
    cut: Int,
    add: String,
) -> R<()> {
    rt::claim(
        crate::conform::range_0_60(&at)?,
        "argument `at` of raft.wire.any_line_is_answered",
    )?;
    rt::claim(
        crate::conform::range_0_3(&cut)?,
        "argument `cut` of raft.wire.any_line_is_answered",
    )?;
    rt::digest::value("m", &m_);
    rt::digest::value("at", &at);
    rt::digest::value("cut", &cut);
    rt::digest::value("add", &add);
    let line: String = written(&m_)?;
    let changed: String = format!(
        "{}{}{}",
        rt::text::take(&line, at),
        add,
        rt::text::drop(&line, at + cut),
    );
    let back: String = match rt::handled(rt::catch(|| written(&read(&changed)?)))? {
        Some(x) => x,
        None => changed.clone(),
    };
    rt::assert(back == changed)?;
    Ok(())
}
