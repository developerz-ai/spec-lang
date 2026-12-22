//! Module `together.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// Rule set `together.laws.Happens`, `together/laws.slg:14`.
/// The calls of `together.room.edit`, `together.room.undo`, `together.room.redo`, `together.room.bring`, `together.room.bring_again`, `together.room.bring_all`: a value of it is a `crate::machine::Event` of one of them.
pub type Happens = crate::machine::Event;

/// Rule set `together.laws.Said`, `together/laws.slg:15`.
/// The calls of `together.room.edit`, `together.room.undo`, `together.room.redo`: a value of it is a `crate::machine::Event` of one of them.
pub type Said = crate::machine::Event;

/// Fn `together.laws.follows`, `together/laws.slg:23`.
pub fn follows(
    log: &[crate::together::model::Change],
    c: &crate::together::model::Change,
) -> R<bool> {
    let mine: Vec<crate::together::model::Change> = rt::list::filter(
        log,
        |it: &crate::together::model::Change| -> R<bool> { Ok(it.name.by == c.name.by) },
    )?;
    Ok(
        (c.name.no == rt::int::add(rt::int::count(mine.len()), 1)?)
            && match_act(log, &mine, &c.act)?,
    )
}

/// Fn `together.laws.match_act`, `together/laws.slg:28`.
pub fn match_act(
    log: &[crate::together::model::Change],
    mine: &[crate::together::model::Change],
    a: &crate::together::model::Act,
) -> R<bool> {
    Ok(
        match a {
            crate::together::model::Act::Edit {
                erased: tmp1,
                after: tmp2,
                before: tmp3,
                ..
            } => {
                let erased = (*tmp1).clone();
                let after = (*tmp2).clone();
                let before = (*tmp3).clone();
                rt::list::all(
                    &rt::list::concat(
                        &rt::list::concat(
                            &erased,
                            &crate::together::shared::listed(&after)?,
                        ),
                        &crate::together::shared::listed(&before)?,
                    ),
                    |k: &crate::together::model::Key| -> R<bool> {
                        rt::list::any(
                            log,
                            |it: &crate::together::model::Change| -> R<bool> {
                                typed_it(it, k)
                            },
                        )
                    },
                )?
            }
            crate::together::model::Act::Undo { no: tmp4, .. } => {
                let no = *tmp4;
                rt::list::any(
                    mine,
                    |it: &crate::together::model::Change| -> R<bool> {
                        Ok(
                            (it.name.no == no)
                                && (matches!(
                                    &it.act,
                                    crate::together::model::Act::Edit { .. }
                                )),
                        )
                    },
                )?
            }
            crate::together::model::Act::Redo { no: tmp5, .. } => {
                let no = *tmp5;
                rt::list::any(
                    mine,
                    |it: &crate::together::model::Change| -> R<bool> {
                        Ok(
                            (it.name.no == no)
                                && (matches!(
                                    &it.act,
                                    crate::together::model::Act::Edit { .. }
                                )),
                        )
                    },
                )?
            }
        },
    )
}

/// Fn `together.laws.typed_it`, `together/laws.slg:35`.
pub fn typed_it(
    c: &crate::together::model::Change,
    key: &crate::together::model::Key,
) -> R<bool> {
    Ok(
        match &c.act {
            crate::together::model::Act::Edit { typed: tmp1, .. } => {
                let typed = (*tmp1).clone();
                (c.name == key.of) && (key.nth < rt::text::size(&typed))
            }
            crate::together::model::Act::Undo { .. } => false,
            crate::together::model::Act::Redo { .. } => false,
        },
    )
}

/// Fn `together.laws.typed_by`, `together/laws.slg:66`.
pub fn typed_by(c: &crate::together::model::Change) -> R<String> {
    Ok(
        match &c.act {
            crate::together::model::Act::Edit { typed: tmp1, .. } => (*tmp1).clone(),
            crate::together::model::Act::Undo { .. } => String::from(""),
            crate::together::model::Act::Redo { .. } => String::from(""),
        },
    )
}

/// Fn `together.laws.is_from`, `together/laws.slg:72`.
pub fn is_from(
    c: &crate::together::model::Cell,
    change: &crate::together::model::Change,
) -> R<bool> {
    let nth: Int = c.key.nth;
    Ok(
        match &change.act {
            crate::together::model::Act::Edit {
                typed: tmp1,
                after: tmp2,
                before: tmp3,
                ..
            } => {
                let typed = (*tmp1).clone();
                let after = (*tmp2).clone();
                let before = (*tmp3).clone();
                ((c.char == rt::text::take(&rt::text::drop(&typed, nth), 1))
                    && (c.before == before))
                    && (c.after
                        == (if nth == 0 {
                            after.clone()
                        } else {
                            Opt::Some(
                                crate::together::model::Key::new(
                                    change.name.clone(),
                                    rt::int::sub(nth, 1)?,
                                )?,
                            )
                        }))
            }
            crate::together::model::Act::Undo { .. } => false,
            crate::together::model::Act::Redo { .. } => false,
        },
    )
}

/// Fn `together.laws.erasers`, `together/laws.slg:84`.
pub fn erasers(
    log: &[crate::together::model::Change],
) -> R<BTreeMap<crate::together::model::Key, BTreeSet<crate::together::model::Name>>> {
    let mut by: BTreeMap<
        crate::together::model::Key,
        BTreeSet<crate::together::model::Name>,
    > = BTreeMap::<
        crate::together::model::Key,
        BTreeSet<crate::together::model::Name>,
    >::new();
    for c in log {
        for key in erased_in(c)? {
            let tmp1 = rt::list::union(
                &match rt::handled(
                    rt::catch(|| Ok(rt::list::map_at(&by, &key)?.to_owned())),
                )? {
                    Some(x) => x,
                    None => BTreeSet::<crate::together::model::Name>::new(),
                },
                &BTreeSet::from([c.name.clone()]),
            );
            let tmp2 = key.clone();
            by.insert(tmp2, tmp1);
        }
    }
    Ok(by.clone())
}

/// Fn `together.laws.erased_in`, `together/laws.slg:92`.
pub fn erased_in(
    c: &crate::together::model::Change,
) -> R<Vec<crate::together::model::Key>> {
    Ok(
        match &c.act {
            crate::together::model::Act::Edit { erased: tmp1, .. } => (*tmp1).clone(),
            crate::together::model::Act::Undo { .. } => {
                Vec::<crate::together::model::Key>::new()
            }
            crate::together::model::Act::Redo { .. } => {
                Vec::<crate::together::model::Key>::new()
            }
        },
    )
}

/// the edits whose last word is that they are undone
///
/// Fn `together.laws.undone`, `together/laws.slg:98`.
pub fn undone(
    log: &[crate::together::model::Change],
) -> R<BTreeSet<crate::together::model::Name>> {
    let mut gone: BTreeSet<crate::together::model::Name> = BTreeSet::<
        crate::together::model::Name,
    >::new();
    for c in log {
        match &c.act {
            crate::together::model::Act::Edit { .. } => {}
            crate::together::model::Act::Undo { no: tmp1, .. } => {
                let no = *tmp1;
                {
                    let tmp2 = crate::together::model::Name::new(c.name.by, no)?;
                    gone.insert(tmp2);
                }
            }
            crate::together::model::Act::Redo { no: tmp3, .. } => {
                let no = *tmp3;
                {
                    let tmp4 = crate::together::model::Name::new(c.name.by, no)?;
                    gone.remove(&tmp4);
                }
            }
        };
    }
    Ok(gone.clone())
}

/// Fn `together.laws.common`, `together/laws.slg:124`.
pub fn common(
    a: &[crate::together::model::Cell],
    b: &[crate::together::model::Cell],
) -> R<Vec<crate::together::model::Key>> {
    let there: Vec<crate::together::model::Key> = rt::list::map(
        b,
        |it: &crate::together::model::Cell| -> R<crate::together::model::Key> {
            Ok(it.key.clone())
        },
    )?;
    rt::list::filter(
        &rt::list::map(
            a,
            |it: &crate::together::model::Cell| -> R<crate::together::model::Key> {
                Ok(it.key.clone())
            },
        )?,
        |it: &crate::together::model::Key| -> R<bool> { Ok(there.contains(it)) },
    )
}

/// Fn `together.laws.still_coming`, `together/laws.slg:142`.
pub fn still_coming(
    sent: &[crate::together::model::Change],
    desks: &BTreeMap<Int, crate::together::desk::Desk>,
    to: Int,
) -> R<Int> {
    rt::claim(
        crate::conform::map_seat_desk(desks)?,
        "argument `desks` of together.laws.still_coming",
    )?;
    rt::claim(
        crate::conform::seat(&to)?,
        "argument `to` of together.laws.still_coming",
    )?;
    Ok(
        if desks.contains_key(&to) {
            rt::int::count(
                crate::together::desk::lacks(rt::list::map_at(desks, &to)?, sent)?.len(),
            )
        } else {
            rt::int::count(sent.len())
        },
    )
}

/// Fn `together.laws.read`, `together/laws.slg:152`.
pub fn read(desks: &BTreeMap<Int, crate::together::desk::Desk>, who: Int) -> R<String> {
    rt::claim(
        crate::conform::map_seat_desk(desks)?,
        "argument `desks` of together.laws.read",
    )?;
    rt::claim(crate::conform::seat(&who)?, "argument `who` of together.laws.read")?;
    Ok(
        if desks.contains_key(&who) {
            crate::together::shared::text(&rt::list::map_at(desks, &who)?.text)?
        } else {
            String::from("")
        },
    )
}

/// Fn `together.laws.spliced`, `together/laws.slg:164`.
pub fn spliced(t: &str, at: Int, cut: Int, add: &str) -> R<String> {
    Ok(
        format!(
            "{}{}{}",
            rt::text::take(t, at),
            add,
            rt::text::drop(t, rt::int::add(at, cut)?),
        ),
    )
}

/// Fn `together.laws.spared`, `together/laws.slg:183`.
pub fn spared(
    before: &crate::together::desk::Desk,
    after: &crate::together::desk::Desk,
    who: Int,
) -> R<bool> {
    rt::claim(crate::conform::site(&who)?, "argument `who` of together.laws.spared")?;
    let was: Vec<crate::together::model::Cell> = rt::list::filter(
        &crate::together::shared::shown(&before.text)?,
        |it: &crate::together::model::Cell| -> R<bool> { Ok(it.key.of.by != who) },
    )?;
    let now: Vec<crate::together::model::Cell> = rt::list::filter(
        &crate::together::shared::shown(&after.text)?,
        |it: &crate::together::model::Cell| -> R<bool> { Ok(it.key.of.by != who) },
    )?;
    Ok(
        rt::list::all(
            &was,
            |it: &crate::together::model::Cell| -> R<bool> { Ok(now.contains(it)) },
        )?
            && rt::list::all(
                &now,
                |c: &crate::together::model::Cell| -> R<bool> {
                    Ok(
                        was.contains(c)
                            || rt::list::all(
                                &c.erased_by.iter().cloned().collect::<Vec<_>>(),
                                |it: &crate::together::model::Name| -> R<bool> {
                                    Ok((it.by == who) || after.text.taken_back.contains(it))
                                },
                            )?,
                    )
                },
            )?,
    )
}

/// Fn `together.laws.onward`, `together/laws.slg:197`.
pub fn onward(line: &[crate::together::model::Cell]) -> R<bool> {
    rt::list::all(
        &(Range {
            lo: 0,
            hi: rt::int::count(line.len()),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<bool> {
            Ok(
                !rt::list::any(
                    line,
                    |it: &crate::together::model::Cell| -> R<bool> {
                        Ok(it.after == Opt::Some(rt::list::at(line, i)?.key.clone()))
                    },
                )?
                    || ((rt::int::add(i, 1)? < rt::int::count(line.len()))
                        && (rt::list::at(line, rt::int::add(i, 1)?)?.after
                            == Opt::Some(rt::list::at(line, i)?.key.clone()))),
            )
        },
    )
}

/// Fn `together.laws.backward`, `together/laws.slg:205`.
pub fn backward(line: &[crate::together::model::Cell]) -> R<bool> {
    rt::list::all(
        &(Range {
            lo: 0,
            hi: rt::int::count(line.len()),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<bool> {
            let b: crate::together::model::Cell = rt::list::at(line, i)?.to_owned();
            let fronts: Vec<Int> = rt::list::filter(
                &(Range {
                    lo: 0,
                    hi: rt::int::count(line.len()),
                    inclusive: false,
                })
                    .list()?,
                |&j: &Int| -> R<bool> {
                    Ok(rt::list::at(line, j)?.before == Opt::Some(b.key.clone()))
                },
            )?;
            Ok(
                ((rt::int::count(fronts.len()) == 0)
                    || (*rt::list::last(&fronts)? == rt::int::sub(i, 1)?))
                    || excused(line, rt::list::at(line, *rt::list::last(&fronts)?)?, i)?,
            )
        },
    )
}

/// Lemma 5: a character that must stand between them, or typing onward would be torn
///
/// Fn `together.laws.excused`, `together/laws.slg:211`.
pub fn excused(
    line: &[crate::together::model::Cell],
    a: &crate::together::model::Cell,
    b: Int,
) -> R<bool> {
    if a.after == rt::list::at(line, b)?.after {
        return Ok(false);
    }
    let from: Int = start_of(line, &a.after)?;
    rt::list::any(
        &(Range {
            lo: rt::int::add(from, 1)?,
            hi: b,
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<bool> { Ok(!stems(line, rt::list::at(line, i)?, &a.after)?) },
    )
}

/// Fn `together.laws.start_of`, `together/laws.slg:218`.
pub fn start_of(
    line: &[crate::together::model::Cell],
    key: &Opt<crate::together::model::Key>,
) -> R<Int> {
    Ok(
        match key {
            Opt::Some(tmp1) => {
                let k = (*tmp1).clone();
                match rt::handled(
                    rt::list::position(
                        line,
                        |it: &crate::together::model::Cell| -> R<bool> {
                            Ok(it.key == k)
                        },
                    ),
                )? {
                    Some(Opt::Some(x)) => x,
                    _ => -1,
                }
            }
            Opt::None => -1,
        },
    )
}

/// typed behind `from`, or behind something that was, and so on
///
/// Fn `together.laws.stems`, `together/laws.slg:223`.
pub fn stems(
    line: &[crate::together::model::Cell],
    c: &crate::together::model::Cell,
    from: &Opt<crate::together::model::Key>,
) -> R<bool> {
    let mut at: Opt<crate::together::model::Key> = c.after.clone();
    for __ in line {
        if at == *from {
            return Ok(true);
        }
        at = if at == Opt::None {
            Opt::None
        } else {
            rt::list::at(line, start_of(line, &at)?)?.after.clone()
        };
    }
    Ok(at == *from)
}

/// a change has the next number of whoever made it, and speaks of what had been typed by then
///
/// Law `together.laws.a_change_follows_what_it_speaks_of`, `together/laws.slg:19`.
pub fn a_change_follows_what_it_speaks_of(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &(Range {
                    lo: 0,
                    hi: rt::int::count(w.sent.len()),
                    inclusive: false,
                })
                    .list()?,
                |&i: &Int| -> R<bool> {
                    follows(&rt::list::take(&w.sent, i)?, rt::list::at(&w.sent, i)?)
                },
            )
        },
    )
}

/// everybody sits on their own seat; the steps back that are left are their edits that hold, the last one first; and forward are those they undid since
///
/// Law `together.laws.a_desk_is_what_its_person_did`, `together/laws.slg:41`.
pub fn a_desk_is_what_its_person_did(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.keys().cloned().collect::<Vec<_>>(),
                |&k: &Int| -> R<bool> {
                    let d: crate::together::desk::Desk = rt::list::map_at(&w.desks, &k)?
                        .to_owned();
                    let mine: Vec<crate::together::model::Change> = rt::list::filter(
                        &w.sent,
                        |it: &crate::together::model::Change| -> R<bool> {
                            Ok(
                                (it.name.by == k)
                                    && (matches!(
                                        &it.act,
                                        crate::together::model::Act::Edit { .. }
                                    )),
                            )
                        },
                    )?;
                    let gone: BTreeSet<crate::together::model::Name> = d
                        .text
                        .taken_back
                        .clone();
                    Ok(
                        (((d.site == k)
                            && (d.done
                                == rt::list::map(
                                    &rt::list::filter(
                                        &mine,
                                        |it: &crate::together::model::Change| -> R<bool> {
                                            Ok(!gone.contains(&it.name))
                                        },
                                    )?,
                                    |it: &crate::together::model::Change| -> R<Int> {
                                        Ok(it.name.no)
                                    },
                                )?))
                            && rt::list::all(
                                &d.undone,
                                |&no: &Int| -> R<bool> {
                                    Ok(
                                        gone.contains(&crate::together::model::Name::new(k, no)?)
                                            && rt::list::all(
                                                &d.done,
                                                |&it: &Int| -> R<bool> { Ok(it < no) },
                                            )?,
                                    )
                                },
                            )?)
                            && (d.undone
                                == rt::list::sort_by(
                                    &d.undone,
                                    |&no: &Int| -> R<Int> { rt::int::neg(no) },
                                    false,
                                )?),
                    )
                },
            )
        },
    )
}

/// every character is there once, as the change that typed it says, with everybody who erased it; and nothing else is
///
/// Law `together.laws.a_text_holds_what_its_changes_say`, `together/laws.slg:53`.
pub fn a_text_holds_what_its_changes_say(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> {
                    let heard: BTreeMap<Int, Int> = d.text.heard.clone();
                    let log: Vec<crate::together::model::Change> = rt::list::filter(
                        &w.sent,
                        |it: &crate::together::model::Change| -> R<bool> {
                            crate::together::shared::has(&heard, &it.name)
                        },
                    )?;
                    let by: BTreeMap<
                        crate::together::model::Key,
                        BTreeSet<crate::together::model::Name>,
                    > = erasers(&log)?;
                    Ok(
                        (((rt::list::sum(
                            &d.text.heard.values().cloned().collect::<Vec<_>>(),
                        )? == rt::int::count(log.len()))
                            && (d.text.taken_back == undone(&log)?))
                            && (rt::int::count(d.text.line.len())
                                == rt::list::sum_by(
                                    &log,
                                    |it: &crate::together::model::Change| -> R<Int> {
                                        Ok(rt::text::size(&typed_by(it)?))
                                    },
                                )?))
                            && rt::list::all(
                                &d.text.line,
                                |c: &crate::together::model::Cell| -> R<bool> {
                                    Ok(
                                        rt::list::any(
                                            &log,
                                            |it: &crate::together::model::Change| -> R<bool> {
                                                Ok((it.name == c.key.of) && is_from(c, it)?)
                                            },
                                        )?
                                            && (c.erased_by
                                                == match rt::handled(
                                                    rt::catch(|| Ok(rt::list::map_at(&by, &c.key)?.to_owned())),
                                                )? {
                                                    Some(x) => x,
                                                    None => BTreeSet::<crate::together::model::Name>::new(),
                                                }),
                                    )
                                },
                            )?,
                    )
                },
            )
        },
    )
}

/// nobody decides, and still they agree: who has heard the same changes reads the same text, whatever order they came in, late and twice
///
/// Law `together.laws.same_changes_same_text`, `together/laws.slg:113`.
pub fn same_changes_same_text(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |a: &crate::together::desk::Desk| -> R<bool> {
                    rt::list::all(
                        &w.desks.values().cloned().collect::<Vec<_>>(),
                        |b: &crate::together::desk::Desk| -> R<bool> {
                            Ok(
                                !((a.site < b.site) && (a.text.heard == b.text.heard))
                                    || (crate::together::shared::text(&a.text)?
                                        == crate::together::shared::text(&b.text)?),
                            )
                        },
                    )
                },
            )
        },
    )
}

/// two characters stand in the same order for everybody who has both, whatever else they have
///
/// Law `together.laws.one_order_for_all`, `together/laws.slg:119`.
pub fn one_order_for_all(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |a: &crate::together::desk::Desk| -> R<bool> {
                    rt::list::all(
                        &w.desks.values().cloned().collect::<Vec<_>>(),
                        |b: &crate::together::desk::Desk| -> R<bool> {
                            Ok(
                                !(a.site < b.site)
                                    || (common(&a.text.line, &b.text.line)?
                                        == common(&b.text.line, &a.text.line)?),
                            )
                        },
                    )
                },
            )
        },
    )
}

/// a message that comes twice changes nothing
///
/// Law `together.laws.twice_is_once`, `together/laws.slg:129`.
pub fn twice_is_once(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> { Ok(s.after == s.before) },
    )
}

/// what the network brings is taken: none of it is refused, and none forgotten
///
/// Law `together.laws.what_comes_is_kept`, `together/laws.slg:133`.
pub fn what_comes_is_kept(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            let to: Int = match &s.event {
                crate::machine::Event::Bring { to: x, .. } => *x,
                crate::machine::Event::BringAll { to: x, .. } => *x,
                #[allow(unreachable_patterns)]
                _ => {
                    return Err(
                        rt::stop("E-TYPE-MISMATCH", "the event has no argument `to`"),
                    );
                }
            };
            let left: Int = still_coming(&s.before.sent, &s.before.desks, to)?;
            Ok(
                still_coming(&s.after.sent, &s.after.desks, to)?
                    == (if matches!(&s.event, crate::machine::Event::BringAll { .. }) {
                        0
                    } else {
                        rt::int::sub(left, 1)?.max(0)
                    }),
            )
        },
    )
}

/// who has been told everything has it all in: nothing waits for what will never come
///
/// Law `together.laws.nothing_waits_for_ever`, `together/laws.slg:145`.
pub fn nothing_waits_for_ever(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> {
                    Ok(
                        !(rt::int::count(crate::together::desk::lacks(d, &w.sent)?.len())
                            == 0) || (rt::int::count(d.text.waiting.len()) == 0),
                    )
                },
            )
        },
    )
}

/// what a person does, they see: so many characters go, those come in their place, and nothing else moves
///
/// Law `together.laws.an_edit_does_what_it_says`, `together/laws.slg:155`.
pub fn an_edit_does_what_it_says(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            let seen: String = read(
                &s.before.desks,
                match &s.event {
                    crate::machine::Event::TogetherRoomEdit { who: x, .. } => *x,
                    #[allow(unreachable_patterns)]
                    _ => {
                        return Err(
                            rt::stop(
                                "E-TYPE-MISMATCH",
                                "the event has no argument `who`",
                            ),
                        );
                    }
                },
            )?;
            Ok(
                (s.reply.is_err())
                    || (read(
                        &s.after.desks,
                        match &s.event {
                            crate::machine::Event::TogetherRoomEdit { who: x, .. } => *x,
                            #[allow(unreachable_patterns)]
                            _ => {
                                return Err(
                                    rt::stop(
                                        "E-TYPE-MISMATCH",
                                        "the event has no argument `who`",
                                    ),
                                );
                            }
                        },
                    )?
                        == spliced(
                            &seen,
                            rt::int::modulo(
                                match &s.event {
                                    crate::machine::Event::TogetherRoomEdit { at: x, .. } => *x,
                                    #[allow(unreachable_patterns)]
                                    _ => {
                                        return Err(
                                            rt::stop(
                                                "E-TYPE-MISMATCH",
                                                "the event has no argument `at`",
                                            ),
                                        );
                                    }
                                },
                                rt::int::add(rt::text::size(&seen), 1)?,
                            )?,
                            match &s.event {
                                crate::machine::Event::TogetherRoomEdit { cut: x, .. } => *x,
                                #[allow(unreachable_patterns)]
                                _ => {
                                    return Err(
                                        rt::stop(
                                            "E-TYPE-MISMATCH",
                                            "the event has no argument `cut`",
                                        ),
                                    );
                                }
                            },
                            &match &s.event {
                                crate::machine::Event::TogetherRoomEdit { add: x, .. } => {
                                    x.clone()
                                }
                                #[allow(unreachable_patterns)]
                                _ => {
                                    return Err(
                                        rt::stop(
                                            "E-TYPE-MISMATCH",
                                            "the event has no argument `add`",
                                        ),
                                    );
                                }
                            },
                        )?),
            )
        },
    )
}

/// nothing typed is lost unless somebody erased it: what a person reads is what was typed by the edits that hold, less what those erased
///
/// Law `together.laws.nothing_typed_is_lost`, `together/laws.slg:166`.
pub fn nothing_typed_is_lost(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> {
                    let heard: BTreeMap<Int, Int> = d.text.heard.clone();
                    let log: Vec<crate::together::model::Change> = rt::list::filter(
                        &w.sent,
                        |it: &crate::together::model::Change| -> R<bool> {
                            crate::together::shared::has(&heard, &it.name)
                        },
                    )?;
                    let gone: BTreeSet<crate::together::model::Name> = undone(&log)?;
                    let hold: Vec<crate::together::model::Change> = rt::list::filter(
                        &log,
                        |it: &crate::together::model::Change| -> R<bool> {
                            Ok(!gone.contains(&it.name))
                        },
                    )?;
                    let erased: Vec<crate::together::model::Key> = rt::list::flat_map(
                        &hold,
                        |
                            it: &crate::together::model::Change,
                        | -> R<Vec<crate::together::model::Key>> { erased_in(it) },
                    )?;
                    let left: Vec<crate::together::model::Key> = rt::list::filter(
                        &rt::list::map(
                            &d.text.line,
                            |
                                it: &crate::together::model::Cell,
                            | -> R<crate::together::model::Key> { Ok(it.key.clone()) },
                        )?,
                        |k: &crate::together::model::Key| -> R<bool> {
                            Ok((!gone.contains(&k.of)) && (!erased.contains(k)))
                        },
                    )?;
                    Ok(
                        rt::list::map(
                            &crate::together::shared::shown(&d.text)?,
                            |
                                it: &crate::together::model::Cell,
                            | -> R<crate::together::model::Key> { Ok(it.key.clone()) },
                        )? == left,
                    )
                },
            )
        },
    )
}

/// undo takes back one's own last edit and nothing else: what others typed is still read, and comes back only where nobody else erased it too
///
/// Law `together.laws.undo_leaves_the_others_alone`, `together/laws.slg:178`.
pub fn undo_leaves_the_others_alone(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                !((matches!(&s.event, crate::machine::Event::TogetherRoomUndo { .. }))
                    && (s.reply.is_ok()))
                    || spared(
                        rt::list::map_at(
                            &s.before.desks,
                            &match &s.event {
                                crate::machine::Event::TogetherRoomEdit { who: x, .. } => *x,
                                crate::machine::Event::TogetherRoomUndo { who: x, .. } => *x,
                                crate::machine::Event::TogetherRoomRedo { who: x, .. } => *x,
                                #[allow(unreachable_patterns)]
                                _ => {
                                    return Err(
                                        rt::stop(
                                            "E-TYPE-MISMATCH",
                                            "the event has no argument `who`",
                                        ),
                                    );
                                }
                            },
                        )?,
                        rt::list::map_at(
                            &s.after.desks,
                            &match &s.event {
                                crate::machine::Event::TogetherRoomEdit { who: x, .. } => *x,
                                crate::machine::Event::TogetherRoomUndo { who: x, .. } => *x,
                                crate::machine::Event::TogetherRoomRedo { who: x, .. } => *x,
                                #[allow(unreachable_patterns)]
                                _ => {
                                    return Err(
                                        rt::stop(
                                            "E-TYPE-MISMATCH",
                                            "the event has no argument `who`",
                                        ),
                                    );
                                }
                            },
                        )?,
                        match &s.event {
                            crate::machine::Event::TogetherRoomEdit { who: x, .. } => *x,
                            crate::machine::Event::TogetherRoomUndo { who: x, .. } => *x,
                            crate::machine::Event::TogetherRoomRedo { who: x, .. } => *x,
                            #[allow(unreachable_patterns)]
                            _ => {
                                return Err(
                                    rt::stop(
                                        "E-TYPE-MISMATCH",
                                        "the event has no argument `who`",
                                    ),
                                );
                            }
                        },
                    )?,
            )
        },
    )
}

/// typing onward: what was typed behind a character stands right behind it; only what others typed there too may be between
///
/// Law `together.laws.typed_onward_stays_together`, `together/laws.slg:193`.
pub fn typed_onward_stays_together(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> { onward(&d.text.line) },
            )
        },
    )
}

/// typing backward, each piece in front of the last: the same, but where typing onward says otherwise
///
/// Law `together.laws.typed_backward_stays_together`, `together/laws.slg:201`.
pub fn typed_backward_stays_together(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> { backward(&d.text.line) },
            )
        },
    )
}

/// two characters typed at the very same place: somebody has to be first, and it is the lower number
///
/// Law `together.laws.a_tie_goes_to_the_lower_number`, `together/laws.slg:233`.
pub fn a_tie_goes_to_the_lower_number(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.desks.values().cloned().collect::<Vec<_>>(),
                |d: &crate::together::desk::Desk| -> R<bool> {
                    rt::list::all(
                        &d.text.line,
                        |b: &crate::together::model::Cell| -> R<bool> {
                            rt::list::all(
                                &rt::list::take(
                                    &d.text.line,
                                    start_of(&d.text.line, &Opt::Some(b.key.clone()))?,
                                )?,
                                |a: &crate::together::model::Cell| -> R<bool> {
                                    Ok(
                                        !((a.after == b.after) && (a.before == b.before))
                                            || (a.key.of.by < b.key.of.by),
                                    )
                                },
                            )
                        },
                    )
                },
            )
        },
    )
}
