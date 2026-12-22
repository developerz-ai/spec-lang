//! Module `raft.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Fn `raft.laws.one_leader_a_term`, `raft/laws.slg:11`.
pub fn one_leader_a_term(w: crate::raft::cluster::World) -> R<bool> {
    rt::list::all(
        &w.elected.values().cloned().collect::<Vec<_>>(),
        |it: BTreeSet<Int>| -> R<bool> { Ok(rt::int::count(it.len()) <= 1) },
    )
}

/// Fn `raft.laws.leaders_only_append`, `raft/laws.slg:17`.
pub fn leaders_only_append(
    was: crate::raft::cluster::World,
    now: crate::raft::cluster::World,
) -> R<bool> {
    rt::list::all(
        &was.servers.keys().cloned().collect::<Vec<_>>(),
        |n: Int| -> R<bool> {
            let one: crate::raft::model::Server = rt::list::map_at(&was.servers, &n)?;
            let two: crate::raft::model::Server = rt::list::map_at(&now.servers, &n)?;
            Ok(
                !(((matches!(&one.role, crate::raft::model::Role::Leader { .. }))
                    && (matches!(&two.role, crate::raft::model::Role::Leader { .. })))
                    && (one.kept.term == two.kept.term))
                    || (rt::list::take(
                        &two.kept.log,
                        rt::int::count(one.kept.log.len()),
                    )? == one.kept.log),
            )
        },
    )
}

/// Fn `raft.laws.logs_match`, `raft/laws.slg:30`.
pub fn logs_match(w: crate::raft::cluster::World) -> R<bool> {
    let logs: Vec<Vec<crate::raft::model::Entry>> = rt::list::map(
        &w.servers.values().cloned().collect::<Vec<_>>(),
        |s: crate::raft::model::Server| -> R<Vec<crate::raft::model::Entry>> {
            Ok(s.kept.log.clone())
        },
    )?;
    rt::list::all(
        &logs,
        |one: Vec<crate::raft::model::Entry>| -> R<bool> {
            rt::list::all(
                &logs,
                |two: Vec<crate::raft::model::Entry>| -> R<bool> {
                    let same: Vec<Int> = rt::list::filter(
                        &(Range {
                            lo: 0,
                            hi: rt::int::count(one.len()).min(rt::int::count(two.len())),
                            inclusive: false,
                        })
                            .list()?,
                        |i: Int| -> R<bool> {
                            Ok(
                                rt::list::at(&one, i)?.term == rt::list::at(&two, i)?.term,
                            )
                        },
                    )?;
                    Ok(
                        (rt::int::count(same.len()) == 0)
                            || (rt::list::take(
                                &one,
                                rt::int::add(rt::list::last(&same)?, 1)?,
                            )?
                                == rt::list::take(
                                    &two,
                                    rt::int::add(rt::list::last(&same)?, 1)?,
                                )?),
                    )
                },
            )
        },
    )
}

/// Fn `raft.laws.leaders_are_complete`, `raft/laws.slg:42`.
pub fn leaders_are_complete(w: crate::raft::cluster::World) -> R<bool> {
    rt::list::all(
        &rt::list::filter(
            &w.servers.values().cloned().collect::<Vec<_>>(),
            |s: crate::raft::model::Server| -> R<bool> {
                Ok(matches!(&s.role, crate::raft::model::Role::Leader { .. }))
            },
        )?,
        |s: crate::raft::model::Server| -> R<bool> {
            rt::list::all(
                &w.applied.iter().cloned().collect::<Vec<_>>(),
                |a: crate::raft::cluster::Applied| -> R<bool> {
                    Ok(
                        !(s.kept.term > a.r#in)
                            || (rt::list::get(&s.kept.log, a.index)
                                == Opt::Some(a.entry.clone())),
                    )
                },
            )
        },
    )
}

/// Fn `raft.laws.machines_agree`, `raft/laws.slg:51`.
pub fn machines_agree(w: crate::raft::cluster::World) -> R<bool> {
    rt::list::all(
        &w.applied.iter().cloned().collect::<Vec<_>>(),
        |a: crate::raft::cluster::Applied| -> R<bool> {
            rt::list::all(
                &w.applied.iter().cloned().collect::<Vec<_>>(),
                |b: crate::raft::cluster::Applied| -> R<bool> {
                    Ok(!(a.index == b.index) || (a.entry == b.entry))
                },
            )
        },
    )
}

/// what figure 3 says of one world
///
/// Fn `raft.laws.agreed`, `raft/laws.slg:54`.
pub fn agreed(w: crate::raft::cluster::World) -> R<bool> {
    Ok(
        ((one_leader_a_term(w.clone())? && logs_match(w.clone())?)
            && leaders_are_complete(w.clone())?) && machines_agree(w.clone())?,
    )
}

/// Election Safety: at most one leader can be elected in a given term. §5.2
///
/// Law `raft.laws.election_safety`, `raft/laws.slg:7`.
pub fn election_safety(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> { one_leader_a_term(w.world.clone()) },
    )
}

/// Leader Append-Only: a leader never overwrites or deletes entries in its log; it only appends new entries. §5.3
///
/// Law `raft.laws.leader_append_only`, `raft/laws.slg:13`.
pub fn leader_append_only(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: crate::machine::Step| -> R<bool> {
            leaders_only_append(s.before.world.clone(), s.after.world.clone())
        },
    )
}

/// Log Matching: if two logs contain an entry with the same index and term, then the logs are identical in all entries up through the given index. §5.3
///
/// Law `raft.laws.log_matching`, `raft/laws.slg:26`.
pub fn log_matching(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> { logs_match(w.world.clone()) },
    )
}

/// Leader Completeness: if a log entry is committed in a given term, then that entry will be present in the logs of the leaders for all higher-numbered terms. §5.4
///
/// Law `raft.laws.leader_completeness`, `raft/laws.slg:38`.
pub fn leader_completeness(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> { leaders_are_complete(w.world.clone()) },
    )
}

/// State Machine Safety: if a server has applied a log entry at a given index to its state machine, no other server will ever apply a different log entry for the same index. §5.4.3
///
/// Law `raft.laws.state_machine_safety`, `raft/laws.slg:47`.
pub fn state_machine_safety(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> { machines_agree(w.world.clone()) },
    )
}
