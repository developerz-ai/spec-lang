//! Module `raft.server`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use std::collections::{BTreeMap, BTreeSet};

/// Record `raft.server.Turn`, `raft/server.slg:25`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Turn {
    pub now: crate::raft::model::Server,
    pub says: Vec<crate::raft::model::Message>,
}

impl Show for Turn {
    fn show(&self) -> String {
        rt::show::record("Turn", &[("now", self.now.show()), ("says", self.says.show())])
    }
}

impl Turn {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        now: crate::raft::model::Server,
        says: Option<Vec<crate::raft::model::Message>>,
    ) -> R<Self> {
        let says = says.unwrap_or_default();
        Ok(Turn { now, says })
    }
}

/// the servers that every log begins with; the others may join
///
/// Constant `raft.server.FOUNDERS`, `raft/server.slg:22`.
pub fn founders() -> R<&'static BTreeSet<Int>> {
    static KEPT: std::sync::OnceLock<BTreeSet<Int>> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { Ok(BTreeSet::from([1, 2, 3])) })
}

/// a server first starts with the entry that says who founded the cluster, so no log is ever empty
///
/// Fn `raft.server.fresh`, `raft/server.slg:27`.
pub fn fresh(founders: &BTreeSet<Int>) -> R<crate::raft::model::Server> {
    rt::claim(
        crate::conform::members(founders)?,
        "argument `founders` of raft.server.fresh",
    )?;
    crate::raft::model::Server::new(
        crate::raft::model::Kept::new(
            None,
            None,
            vec![
                crate::raft::model::Entry::new(
                    0,
                    crate::raft::model::What::new_cluster(founders.to_owned())?,
                )?,
            ],
        )?,
        None,
        None,
    )
}

/// what was stored comes back, and nothing else (§5.5, figure 2)
///
/// Fn `raft.server.restart`, `raft/server.slg:30`.
pub fn restart(s: &crate::raft::model::Server) -> R<crate::raft::model::Server> {
    crate::raft::model::Server::new(s.kept.clone(), None, None)
}

/// Fn `raft.server.leads`, `raft/server.slg:33`.
pub fn leads(s: &crate::raft::model::Server) -> R<bool> {
    Ok(matches!(&s.role, crate::raft::model::Role::Leader { .. }))
}

/// no word from a leader: a new term, a vote for myself, and the others are asked for theirs (§5.2); a server outside the cluster waits until it is let in
///
/// Fn `raft.server.time_out`, `raft/server.slg:35`.
pub fn time_out(me: Int, s: &crate::raft::model::Server) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.time_out")?;
    if !crate::raft::model::members(&s.kept.log)?.contains(&me) {
        return Turn::new(s.to_owned(), None);
    }
    let mut tmp1 = s.kept.clone();
    let tmp2 = rt::int::add(s.kept.term, 1)?;
    rt::claim(crate::conform::term(&tmp2)?, "field `term`")?;
    tmp1.term = tmp2;
    let tmp3 = Opt::Some(me);
    rt::claim(crate::conform::option_server_no(&tmp3)?, "field `vote`")?;
    tmp1.vote = tmp3;
    let kept: crate::raft::model::Kept = tmp1;
    let ask: crate::raft::model::Says = crate::raft::model::Says::AskVote {
        last: crate::raft::model::end(&kept.log)?,
    };
    let asked: Vec<crate::raft::model::Message> = rt::list::map(
        &others(me, &kept)?,
        |&n: &Int| -> R<crate::raft::model::Message> {
            crate::raft::model::Message::new(me, n, kept.term, ask.clone())
        },
    )?;
    let mut tmp4 = s.to_owned();
    let tmp5 = kept.clone();
    tmp4.kept = tmp5;
    let turn: Turn = counted(me, &tmp4, &BTreeSet::from([me]))?;
    let mut tmp6 = turn.clone();
    let tmp7 = rt::list::concat(&asked, &turn.says);
    tmp6.says = tmp7;
    Ok(tmp6)
}

/// Fn `raft.server.others`, `raft/server.slg:45`.
pub fn others(me: Int, kept: &crate::raft::model::Kept) -> R<Vec<Int>> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.others")?;
    let result: Vec<Int> = rt::list::filter(
        &crate::raft::model::members(&kept.log)?.iter().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> { Ok(it != me) },
    )?;
    rt::claim(
        crate::conform::list_server_no(&result)?,
        "the result of raft.server.others",
    )?;
    Ok(result)
}

/// votes from a majority of the cluster make a leader, who says so at once (§5.2)
///
/// Fn `raft.server.counted`, `raft/server.slg:47`.
pub fn counted(
    me: Int,
    s: &crate::raft::model::Server,
    votes: &BTreeSet<Int>,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.counted")?;
    rt::claim(
        crate::conform::set_server_no(votes)?,
        "argument `votes` of raft.server.counted",
    )?;
    if !crate::raft::model::majority(
        &crate::raft::model::members(&s.kept.log)?,
        votes,
    )? {
        let mut tmp1 = s.to_owned();
        let tmp2 = crate::raft::model::Role::new_candidate(votes.to_owned())?;
        tmp1.role = tmp2;
        return Turn::new(tmp1, None);
    }
    let mut tmp3 = s.to_owned();
    let tmp4 = new_leader(&s.kept.log)?;
    tmp3.role = tmp4;
    let now: crate::raft::model::Server = tmp3;
    Turn::new(now.clone(), Some(beat(me, &now)?))
}

/// a leader first believes every log to be as its own, and knows of none (§5.3)
///
/// Fn `raft.server.new_leader`, `raft/server.slg:54`.
pub fn new_leader(log: &[crate::raft::model::Entry]) -> R<crate::raft::model::Role> {
    let mut next: BTreeMap<Int, Int> = BTreeMap::<Int, Int>::new();
    rt::claim(crate::conform::map_server_no_index(&next)?, "`next`")?;
    for n in (Range {
        lo: 1,
        hi: 5,
        inclusive: true,
    })
        .list()?
    {
        let tmp1 = rt::int::count(log.len());
        rt::claim(crate::conform::index(&tmp1)?, "a write to next")?;
        rt::claim(crate::conform::server_no(&n)?, "a write to next")?;
        next.insert(n, tmp1);
    }
    crate::raft::model::Role::new_leader(next.clone(), BTreeMap::<Int, Int>::new())
}

/// a leader keeps telling every other member what it lacks, or that it lacks nothing (§5.2, §5.3)
///
/// Fn `raft.server.beat`, `raft/server.slg:61`.
pub fn beat(
    me: Int,
    s: &crate::raft::model::Server,
) -> R<Vec<crate::raft::model::Message>> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.beat")?;
    rt::list::flat_map(
        &others(me, &s.kept)?,
        |&n: &Int| -> R<Vec<crate::raft::model::Message>> { shown(me, s, n) },
    )
}

/// Fn `raft.server.shown`, `raft/server.slg:65`.
pub fn shown(
    me: Int,
    s: &crate::raft::model::Server,
    to: Int,
) -> R<Vec<crate::raft::model::Message>> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.shown")?;
    rt::claim(crate::conform::server_no(&to)?, "argument `to` of raft.server.shown")?;
    Ok(
        match &s.role {
            crate::raft::model::Role::Leader { next: tmp1, .. } => {
                let next = (*tmp1).clone();
                {
                    let log: Vec<crate::raft::model::Entry> = s.kept.log.clone();
                    let after: crate::raft::model::Place = crate::raft::model::Place::new(
                        rt::list::at(
                                &log,
                                rt::int::sub(*rt::list::map_at(&next, &to)?, 1)?,
                            )?
                            .term,
                        rt::int::sub(*rt::list::map_at(&next, &to)?, 1)?,
                    )?;
                    vec![
                        crate::raft::model::Message::new(
                            me,
                            to,
                            s.kept.term,
                            crate::raft::model::Says::new_append(
                                after.clone(),
                                rt::list::drop(&log, *rt::list::map_at(&next, &to)?)?,
                                s.commit,
                            )?,
                        )?,
                    ]
                }
            }
            _ => Vec::<crate::raft::model::Message>::new(),
        },
    )
}

/// a leader appends to its own log and shows the others (§5.3)
///
/// Fn `raft.server.append`, `raft/server.slg:81`.
pub fn append(
    me: Int,
    s: &crate::raft::model::Server,
    what: &crate::raft::model::What,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.append")?;
    if !leads(s)? {
        return Turn::new(s.to_owned(), None);
    }
    let log: Vec<crate::raft::model::Entry> = rt::list::concat(
        &s.kept.log,
        &[crate::raft::model::Entry::new(s.kept.term, what.to_owned())?],
    );
    let tmp3 = s.to_owned();
    let mut tmp1 = s.kept.clone();
    let tmp2 = log.clone();
    tmp1.log = tmp2;
    let mut tmp4 = tmp3;
    let tmp5 = tmp1;
    tmp4.kept = tmp5;
    let now: crate::raft::model::Server = settled(me, &tmp4)?;
    Turn::new(now.clone(), Some(beat(me, &now)?))
}

/// a message of a later term ends whatever this server was doing in its own (§5.1)
///
/// Fn `raft.server.caught_up`, `raft/server.slg:89`.
pub fn caught_up(
    s: &crate::raft::model::Server,
    term: Int,
) -> R<crate::raft::model::Server> {
    rt::claim(crate::conform::term(&term)?, "argument `term` of raft.server.caught_up")?;
    Ok(
        if term > s.kept.term {
            {
                let tmp4 = s.to_owned();
                let mut tmp1 = s.kept.clone();
                let tmp2 = term;
                rt::claim(crate::conform::term(&tmp2)?, "field `term`")?;
                tmp1.term = tmp2;
                let tmp3 = Opt::None;
                rt::claim(crate::conform::option_server_no(&tmp3)?, "field `vote`")?;
                tmp1.vote = tmp3;
                let mut tmp5 = tmp4;
                let tmp6 = tmp1;
                tmp5.kept = tmp6;
                let tmp7 = crate::raft::model::Role::Follower;
                tmp5.role = tmp7;
                tmp5
            }
        } else {
            s.to_owned()
        },
    )
}

/// a request of a past term is refused with the present one, an answer of a past term says nothing (§5.1)
///
/// Fn `raft.server.hear`, `raft/server.slg:94`.
pub fn hear(
    me: Int,
    s: &crate::raft::model::Server,
    m_: &crate::raft::model::Message,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.hear")?;
    let now: crate::raft::model::Server = caught_up(s, m_.term)?;
    let timely: bool = m_.term == now.kept.term;
    Ok(
        match &m_.says {
            crate::raft::model::Says::AskVote { last: tmp1, .. } => {
                let last = (*tmp1).clone();
                vote(me, &now, m_.from, &last, timely)?
            }
            crate::raft::model::Says::Vote { yes: tmp2, .. } => {
                let yes = *tmp2;
                if timely && yes {
                    voted(me, &now, m_.from)?
                } else {
                    Turn::new(now.clone(), None)?
                }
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
                if timely {
                    follow(me, &now, m_.from, &after, &entries, commit)?
                } else {
                    answer(
                        me,
                        &now,
                        m_.from,
                        &crate::raft::model::Says::new_appended(Opt::None)?,
                    )?
                }
            }
            crate::raft::model::Says::Appended { upto: tmp6, .. } => {
                let upto = (*tmp6).clone();
                if timely {
                    told(me, &now, m_.from, &upto)?
                } else {
                    Turn::new(now.clone(), None)?
                }
            }
        },
    )
}

/// Fn `raft.server.answer`, `raft/server.slg:109`.
pub fn answer(
    me: Int,
    s: &crate::raft::model::Server,
    to: Int,
    says: &crate::raft::model::Says,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.answer")?;
    rt::claim(crate::conform::server_no(&to)?, "argument `to` of raft.server.answer")?;
    Turn::new(
        s.to_owned(),
        Some(
            vec![crate::raft::model::Message::new(me, to, s.kept.term, says.to_owned())?],
        ),
    )
}

/// one vote in a term, first come, first served (§5.2), and only for a log at least as up to date as mine (§5.4.1)
///
/// Fn `raft.server.vote`, `raft/server.slg:112`.
pub fn vote(
    me: Int,
    s: &crate::raft::model::Server,
    asks: Int,
    last: &crate::raft::model::Place,
    timely: bool,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.vote")?;
    rt::claim(crate::conform::server_no(&asks)?, "argument `asks` of raft.server.vote")?;
    let yes: bool = (timely
        && (match s.kept.vote.clone() {
            Opt::Some(x) => x,
            Opt::None => asks,
        } == asks))
        && crate::raft::model::up_to_date(last, &crate::raft::model::end(&s.kept.log)?)?;
    let now: crate::raft::model::Server = if yes {
        {
            let tmp3 = s.to_owned();
            let mut tmp1 = s.kept.clone();
            let tmp2 = Opt::Some(asks);
            rt::claim(crate::conform::option_server_no(&tmp2)?, "field `vote`")?;
            tmp1.vote = tmp2;
            let mut tmp4 = tmp3;
            let tmp5 = tmp1;
            tmp4.kept = tmp5;
            tmp4
        }
    } else {
        s.to_owned()
    };
    answer(
        me,
        &now,
        asks,
        &(crate::raft::model::Says::Vote {
            yes,
        }),
    )
}

/// Fn `raft.server.voted`, `raft/server.slg:119`.
pub fn voted(me: Int, s: &crate::raft::model::Server, by: Int) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.voted")?;
    rt::claim(crate::conform::server_no(&by)?, "argument `by` of raft.server.voted")?;
    Ok(
        match &s.role {
            crate::raft::model::Role::Candidate { votes: tmp1, .. } => {
                let votes = (*tmp1).clone();
                counted(me, s, &rt::list::union(&votes, &BTreeSet::from([by])))?
            }
            _ => Turn::new(s.to_owned(), None)?,
        },
    )
}

/// a follower's log becomes the leader's as far as the leader has shown it (§5.3); a candidate has lost (§5.2)
///
/// Fn `raft.server.follow`, `raft/server.slg:124`.
pub fn follow(
    me: Int,
    s: &crate::raft::model::Server,
    leader: Int,
    after: &crate::raft::model::Place,
    entries: &[crate::raft::model::Entry],
    commit: Int,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.follow")?;
    rt::claim(
        crate::conform::server_no(&leader)?,
        "argument `leader` of raft.server.follow",
    )?;
    rt::claim(
        crate::conform::index(&commit)?,
        "argument `commit` of raft.server.follow",
    )?;
    if !crate::raft::model::agrees(&s.kept.log, after)? {
        let mut tmp1 = s.to_owned();
        let tmp2 = crate::raft::model::Role::Follower;
        tmp1.role = tmp2;
        return answer(
            me,
            &tmp1,
            leader,
            &crate::raft::model::Says::new_appended(Opt::None)?,
        );
    }
    let upto: Int = rt::int::add(after.index, rt::int::count(entries.len()))?;
    let log: Vec<crate::raft::model::Entry> = merged(
        &s.kept.log,
        rt::int::add(after.index, 1)?,
        entries,
    )?;
    let mut tmp3 = s.kept.clone();
    let tmp4 = log.clone();
    tmp3.log = tmp4;
    let now: crate::raft::model::Server = crate::raft::model::Server::new(
        tmp3,
        None,
        Some(s.commit.max(commit.min(upto))),
    )?;
    answer(me, &now, leader, &crate::raft::model::Says::new_appended(Opt::Some(upto))?)
}

/// only an entry of another term goes, and all after it; a late message that shows less takes nothing back (§5.3)
///
/// Fn `raft.server.merged`, `raft/server.slg:142`.
pub fn merged(
    log: &[crate::raft::model::Entry],
    from: Int,
    entries: &[crate::raft::model::Entry],
) -> R<Vec<crate::raft::model::Entry>> {
    rt::claim(crate::conform::index(&from)?, "argument `from` of raft.server.merged")?;
    let clash: Vec<Int> = rt::list::filter(
        &(Range {
            lo: 0,
            hi: rt::int::count(entries.len()),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<bool> {
            Ok(
                !crate::raft::model::agrees(
                    log,
                    &crate::raft::model::Place::new(
                        rt::list::at(entries, i)?.term,
                        rt::int::add(from, i)?,
                    )?,
                )?,
            )
        },
    )?;
    Ok(
        if rt::int::count(clash.len()) == 0 {
            log.to_owned()
        } else {
            rt::list::concat(
                &rt::list::take(log, rt::int::add(from, *rt::list::at(&clash, 0)?)?)?,
                &rt::list::drop(entries, *rt::list::at(&clash, 0)?)?,
            )
        },
    )
}

/// a follower's answer says how much of the leader's log it holds, or that it must be shown one entry more (§5.3)
///
/// Fn `raft.server.told`, `raft/server.slg:149`.
pub fn told(
    me: Int,
    s: &crate::raft::model::Server,
    by: Int,
    upto: &Opt<Int>,
) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.told")?;
    rt::claim(crate::conform::server_no(&by)?, "argument `by` of raft.server.told")?;
    rt::claim(
        crate::conform::option_index(upto)?,
        "argument `upto` of raft.server.told",
    )?;
    Ok(
        match &s.role {
            crate::raft::model::Role::Leader { next: tmp1, held: tmp2, .. } => {
                let next = (*tmp1).clone();
                let held = (*tmp2).clone();
                match upto {
                    Opt::Some(tmp3) => {
                        let i = *tmp3;
                        {
                            let mut known: BTreeMap<Int, Int> = held.clone();
                            let tmp4 = i
                                .max(
                                    match rt::handled(
                                        rt::catch(|| Ok(*rt::list::map_at(&held, &by)?)),
                                    )? {
                                        Some(x) => x,
                                        None => 0,
                                    },
                                );
                            known.insert(by, tmp4);
                            let mut after: BTreeMap<Int, Int> = next.clone();
                            let tmp5 = rt::int::add(*rt::list::map_at(&known, &by)?, 1)?;
                            after.insert(by, tmp5);
                            let mut tmp6 = s.to_owned();
                            let tmp7 = crate::raft::model::Role::new_leader(
                                after.clone(),
                                known.clone(),
                            )?;
                            tmp6.role = tmp7;
                            Turn::new(settled(me, &tmp6)?, None)?
                        }
                    }
                    Opt::None => {
                        let mut after: BTreeMap<Int, Int> = next.clone();
                        let tmp8 = rt::int::sub(*rt::list::map_at(&next, &by)?, 1)?
                            .max(1);
                        after.insert(by, tmp8);
                        let mut tmp9 = s.to_owned();
                        let tmp10 = crate::raft::model::Role::new_leader(
                            after.clone(),
                            held.clone(),
                        )?;
                        tmp9.role = tmp10;
                        let now: crate::raft::model::Server = tmp9;
                        Turn::new(now.clone(), Some(shown(me, &now, by)?))?
                    }
                }
            }
            _ => Turn::new(s.to_owned(), None)?,
        },
    )
}

/// an entry of the leader's own term that a majority holds is committed, and every entry before it (§5.3); one of an older term is not, however many hold it: a later leader may still replace it (§5.4.2, figure 8)
///
/// Fn `raft.server.settled`, `raft/server.slg:169`.
pub fn settled(
    me: Int,
    s: &crate::raft::model::Server,
) -> R<crate::raft::model::Server> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.settled")?;
    Ok(
        match &s.role {
            crate::raft::model::Role::Leader { held: tmp1, .. } => {
                let held = (*tmp1).clone();
                {
                    let log: Vec<crate::raft::model::Entry> = s.kept.log.clone();
                    let all: BTreeSet<Int> = crate::raft::model::members(&log)?;
                    let there: Vec<Int> = rt::list::filter(
                        &(Range {
                            lo: rt::int::add(s.commit, 1)?,
                            hi: rt::int::count(log.len()),
                            inclusive: false,
                        })
                            .list()?,
                        |&i: &Int| -> R<bool> {
                            Ok(
                                (rt::list::at(&log, i)?.term == s.kept.term)
                                    && crate::raft::model::majority(
                                        &all,
                                        &rt::list::filter(
                                                &all.iter().cloned().collect::<Vec<_>>(),
                                                |&n: &Int| -> R<bool> {
                                                    Ok(
                                                        (n == me)
                                                            || (match rt::handled(
                                                                rt::catch(|| Ok(*rt::list::map_at(&held, &n)?)),
                                                            )? {
                                                                Some(x) => x,
                                                                None => 0,
                                                            } >= i),
                                                    )
                                                },
                                            )?
                                            .iter()
                                            .cloned()
                                            .collect::<BTreeSet<_>>(),
                                    )?,
                            )
                        },
                    )?;
                    let mut tmp2 = s.to_owned();
                    let tmp3 = match rt::handled(rt::list::max(&there))? {
                        Some(x) => x,
                        None => s.commit,
                    };
                    rt::claim(crate::conform::index(&tmp3)?, "field `commit`")?;
                    tmp2.commit = tmp3;
                    tmp2
                }
            }
            _ => s.to_owned(),
        },
    )
}

/// one server joins, or leaves when it is a member (D§4.1)
///
/// Fn `raft.server.change`, `raft/server.slg:181`.
pub fn change(me: Int, s: &crate::raft::model::Server, who: Int) -> R<Turn> {
    rt::claim(crate::conform::server_no(&me)?, "argument `me` of raft.server.change")?;
    rt::claim(crate::conform::server_no(&who)?, "argument `who` of raft.server.change")?;
    let all: BTreeSet<Int> = crate::raft::model::members(&s.kept.log)?;
    let next: BTreeSet<Int> = if all.contains(&who) {
        rt::list::filter(
                &all.iter().cloned().collect::<Vec<_>>(),
                |&it: &Int| -> R<bool> { Ok(it != who) },
            )?
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>()
    } else {
        rt::list::union(&all, &BTreeSet::from([who]))
    };
    Ok(
        if (rt::int::count(next.len()) > 0) && may_change(s)? {
            append(me, s, &crate::raft::model::What::new_cluster(next.clone())?)?
        } else {
            Turn::new(s.to_owned(), None)?
        },
    )
}

/// one change at a time (D§4.1), and none before the leader has committed an entry of its own term, which is the correction that came after D§4.1 was printed: until then a change of an earlier leader may still be under way
///
/// Fn `raft.server.may_change`, `raft/server.slg:188`.
pub fn may_change(s: &crate::raft::model::Server) -> R<bool> {
    Ok(
        rt::list::all(
            &rt::list::drop(&s.kept.log, rt::int::add(s.commit, 1)?)?,
            |e: &crate::raft::model::Entry| -> R<bool> {
                Ok(matches!(&e.what, crate::raft::model::What::Put { .. }))
            },
        )?
            && rt::list::any(
                &rt::list::take(&s.kept.log, rt::int::add(s.commit, 1)?)?,
                |it: &crate::raft::model::Entry| -> R<bool> {
                    Ok(it.term == s.kept.term)
                },
            )?,
    )
}
