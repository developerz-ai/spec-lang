//! Module `raft.wire`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `raft.wire.written`, `raft/wire.slg:11`.
pub fn written(m_: crate::raft::model::Message) -> R<String> {
    Ok(
        format!(
            "{} {} {} {}",
            m_.from.show(),
            m_.to.show(),
            m_.term.show(),
            said(m_.says.clone())?,
        ),
    )
}

/// Fn `raft.wire.said`, `raft/wire.slg:32`.
pub fn said(says: crate::raft::model::Says) -> R<String> {
    Ok(
        match &says {
            crate::raft::model::Says::AskVote { last: tmp1, .. } => {
                let last = (*tmp1).clone();
                format!("ask {} {}", last.term.show(), last.index.show())
            }
            crate::raft::model::Says::Vote { yes: tmp2, .. } => {
                let yes = *tmp2;
                if yes { String::from("yes") } else { String::from("no") }
            }
            crate::raft::model::Says::Append {
                after: tmp3,
                entries: tmp4,
                commit: tmp5,
                ..
            } => {
                let after = (*tmp3).clone();
                let entries = (*tmp4).clone();
                let commit = *tmp5;
                {
                    let shown: String = rt::list::map(
                            &entries,
                            |e: crate::raft::model::Entry| -> R<String> {
                                Ok(format!(" {}", entry(e.clone())?))
                            },
                        )?
                        .join(String::from("").as_str());
                    format!(
                        "append {} {} {}{}",
                        after.term.show(),
                        after.index.show(),
                        commit.show(),
                        shown,
                    )
                }
            }
            crate::raft::model::Says::Appended { upto: tmp6, .. } => {
                let upto = (*tmp6).clone();
                match &upto {
                    Opt::Some(tmp7) => {
                        let i = *tmp7;
                        format!("upto {}", i.show())
                    }
                    Opt::None => String::from("lacks"),
                }
            }
        },
    )
}

/// Fn `raft.wire.entry`, `raft/wire.slg:45`.
pub fn entry(e: crate::raft::model::Entry) -> R<String> {
    Ok(
        match &e.what {
            crate::raft::model::What::Put { value: tmp1, .. } => {
                let value = *tmp1;
                format!("{}:{}", e.term.show(), value.show())
            }
            crate::raft::model::What::Cluster { of: tmp2, .. } => {
                let of = (*tmp2).clone();
                {
                    let all: String = rt::list::map(
                            &of.iter().cloned().collect::<Vec<_>>(),
                            |n: Int| -> R<String> { Ok(n.show()) },
                        )?
                        .join(String::from(",").as_str());
                    format!("{}={}", e.term.show(), all)
                }
            }
        },
    )
}

/// only a line that `written` makes is a message: whatever else is read here would be written another way
///
/// Fn `raft.wire.read`, `raft/wire.slg:53`.
pub fn read(line: String) -> R<crate::raft::model::Message> {
    let m_: crate::raft::model::Message = match rt::handled(
        rt::catch(|| parsed(rt::text::split(&line, &String::from(" "))?)),
    )? {
        Some(x) => x,
        None => return Err(rt::fail("NotAMessage", vec![])),
    };
    if written(m_.clone())? != line {
        return Err(rt::fail("NotAMessage", vec![]));
    }
    Ok(m_.clone())
}

/// Fn `raft.wire.parsed`, `raft/wire.slg:73`.
pub fn parsed(words: Vec<String>) -> R<crate::raft::model::Message> {
    crate::raft::model::Message::new(
        server_of(rt::list::at(&words, 0)?)?,
        server_of(rt::list::at(&words, 1)?)?,
        number_of(rt::list::at(&words, 2)?)?,
        heard(rt::list::at(&words, 3)?, rt::list::drop(&words, 4)?)?,
    )
}

/// Fn `raft.wire.heard`, `raft/wire.slg:80`.
pub fn heard(verb: String, rest: Vec<String>) -> R<crate::raft::model::Says> {
    Ok(
        if verb == String::from("ask") {
            crate::raft::model::Says::AskVote {
                last: place_of(rest.clone())?,
            }
        } else if verb == String::from("yes") {
            crate::raft::model::Says::Vote {
                yes: true,
            }
        } else if verb == String::from("no") {
            crate::raft::model::Says::Vote {
                yes: false,
            }
        } else if verb == String::from("append") {
            crate::raft::model::Says::new_append(
                place_of(rest.clone())?,
                rt::list::map(
                    &rt::list::drop(&rest, 3)?,
                    |it: String| -> R<crate::raft::model::Entry> { entry_of(it.clone()) },
                )?,
                number_of(rt::list::at(&rest, 2)?)?,
            )?
        } else if verb == String::from("upto") {
            crate::raft::model::Says::new_appended(
                Opt::Some(number_of(rt::list::at(&rest, 0)?)?),
            )?
        } else if verb == String::from("lacks") {
            crate::raft::model::Says::new_appended(Opt::None)?
        } else {
            return Err(rt::fail("NotAMessage", vec![]))
        },
    )
}

/// Fn `raft.wire.place_of`, `raft/wire.slg:91`.
pub fn place_of(words: Vec<String>) -> R<crate::raft::model::Place> {
    crate::raft::model::Place::new(
        number_of(rt::list::at(&words, 0)?)?,
        number_of(rt::list::at(&words, 1)?)?,
    )
}

/// Fn `raft.wire.entry_of`, `raft/wire.slg:93`.
pub fn entry_of(word: String) -> R<crate::raft::model::Entry> {
    let put: Vec<String> = rt::text::split(&word, &String::from(":"))?;
    if rt::int::count(put.len()) == 2 {
        return Ok(
            crate::raft::model::Entry::new(
                number_of(rt::list::at(&put, 0)?)?,
                crate::raft::model::What::new_put(value_of(rt::list::at(&put, 1)?)?)?,
            )?,
        );
    }
    let parts: Vec<String> = rt::text::split(&word, &String::from("="))?;
    let mut of: BTreeSet<Int> = BTreeSet::<Int>::new();
    rt::claim(crate::conform::set_server_no(&of)?, "`of`")?;
    for one in rt::text::split(&rt::list::at(&parts, 1)?, &String::from(","))? {
        let tmp1 = server_of(one.clone())?;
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
/// Fn `raft.wire.number_of`, `raft/wire.slg:102`.
pub fn number_of(t: String) -> R<Int> {
    if (rt::text::size(&t) > 30)
        || (!rt::list::all(
            &rt::text::bytes(&t),
            |it: Int| -> R<bool> {
                let tmp1 = 48;
                Ok({
                    let tmp2 = it;
                    tmp1 <= tmp2
                        && {
                            let tmp3 = 57;
                            tmp2 <= tmp3
                        }
                })
            },
        )?)
    {
        return Err(rt::fail("NotAMessage", vec![]));
    }
    rt::list::fold(
        &rt::text::bytes(&t),
        0,
        |n: Int, digit: Int| -> R<Int> {
            rt::int::sub(rt::int::add(rt::int::mul(n, 10)?, digit)?, 48)
        },
    )
}

/// Fn `raft.wire.server_of`, `raft/wire.slg:108`.
pub fn server_of(t: String) -> R<Int> {
    let result: Int = {
        let n: Int = number_of(t.clone())?;
        if (n < 1) || (n > 5) {
            return Err(rt::fail("NotAMessage", vec![]));
        }
        n
    };
    rt::claim(crate::conform::server_no(&result)?, "the result of raft.wire.server_of")?;
    Ok(result)
}

/// Fn `raft.wire.value_of`, `raft/wire.slg:114`.
pub fn value_of(t: String) -> R<Int> {
    let result: Int = {
        let n: Int = number_of(t.clone())?;
        if n > 9 {
            return Err(rt::fail("NotAMessage", vec![]));
        }
        n
    };
    rt::claim(crate::conform::value(&result)?, "the result of raft.wire.value_of")?;
    Ok(result)
}

/// what is sent is what is heard
///
/// Test `raft.wire.every_message_comes_back`, `raft/wire.slg:120`.
pub fn every_message_comes_back(
    _m: &mut Machine,
    m_: crate::raft::model::Message,
) -> R<()> {
    rt::digest::value("m", &m_);
    let tmp1 = rt::settle(rt::catch(|| read(written(m_.clone())?)))?;
    rt::expect_value(tmp1, m_.clone())?;
    Ok(())
}

/// a line from anywhere is a message or is refused; it never stops a server
///
/// Test `raft.wire.any_line_is_answered`, `raft/wire.slg:125`.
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
    let line: String = written(m_.clone())?;
    let changed: String = format!(
        "{}{}{}",
        rt::text::take(&line, at),
        add,
        rt::text::drop(&line, rt::int::add(at, cut)?),
    );
    let back: String = match rt::handled(
        rt::catch(|| written(read(changed.clone())?)),
    )? {
        Some(x) => x,
        None => changed.clone(),
    };
    rt::assert(back == changed)?;
    Ok(())
}
