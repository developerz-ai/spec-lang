//! Module `raft.node`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// Rule `raft.node.done`, `raft/node.slg:18`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn done(m: &mut Machine, turn: crate::raft::server::Turn) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            m.set_here(turn.now.clone());
            for m_ in turn.says.clone() {
                crate::machine::out_line(m, crate::raft::wire::written(m_.clone())?)?;
            }
            Ok(())
        },
    )
}

/// a process that starts has what was stored, and nothing else (§5.5)
///
/// Rule `raft.node.start`, `raft/node.slg:23`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn start(m: &mut Machine, no: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::server_no(&no)?,
                "argument `no` of raft.node.start",
            )?;
            rt::claim(crate::conform::server_no(&no)?, "a write to raft.node.me")?;
            m.set_me(no);
            m.set_here(crate::raft::server::restart(m.world.here.clone())?);
            Ok(())
        },
    )
}

/// the clock says that no word came from a leader for too long (§5.2)
///
/// Rule `raft.node.time_out`, `raft/node.slg:31`.
///
/// One atomic step: nothing can end it after its first write.
pub fn time_out(m: &mut Machine) -> R<()> {
    let tmp1 = m.world.me;
    let tmp2 = crate::raft::server::time_out(tmp1, m.world.here.clone())?;
    done(m, tmp2)?;
    Ok(())
}

/// the clock says that it is time to tell the others (§5.2)
///
/// Rule `raft.node.beat`, `raft/node.slg:38`.
///
/// One atomic step: nothing can end it after its first write.
pub fn beat(m: &mut Machine) -> R<()> {
    let tmp2 = m.world.here.clone();
    let tmp1 = m.world.me;
    let tmp3 = crate::raft::server::Turn::new(
        tmp2,
        Some(crate::raft::server::beat(tmp1, m.world.here.clone())?),
    )?;
    done(m, tmp3)?;
    Ok(())
}

/// a line of another server
///
/// Rule `raft.node.hear`, `raft/node.slg:45`.
///
/// One atomic step: nothing can end it after its first write.
pub fn hear(m: &mut Machine, line: String) -> R<()> {
    rt::guard(
        rt::catch(|| Ok({
            let tmp1 = crate::raft::wire::read(line.clone())?.to;
            tmp1 == m.world.me
        })),
        "NotForMe",
    )?;
    let tmp2 = m.world.me;
    let tmp3 = crate::raft::server::hear(
        tmp2,
        m.world.here.clone(),
        crate::raft::wire::read(line.clone())?,
    )?;
    done(m, tmp3)?;
    Ok(())
}

/// a client asks for a value to be appended; whoever does not lead sends it on (§5.1)
///
/// Rule `raft.node.ask`, `raft/node.slg:53`.
///
/// One atomic step: nothing can end it after its first write.
pub fn ask(m: &mut Machine, value: Int) -> R<()> {
    rt::claim(crate::conform::value(&value)?, "argument `value` of raft.node.ask")?;
    rt::guard(crate::raft::server::leads(m.world.here.clone()), "NotLeader")?;
    let tmp1 = m.world.me;
    let tmp2 = crate::raft::server::append(
        tmp1,
        m.world.here.clone(),
        crate::raft::model::What::new_put(value)?,
    )?;
    done(m, tmp2)?;
    Ok(())
}

/// somebody asks for one server more, or one less (D§4.1)
///
/// Rule `raft.node.change`, `raft/node.slg:61`.
///
/// One atomic step: nothing can end it after its first write.
pub fn change(m: &mut Machine, who: Int) -> R<()> {
    rt::claim(crate::conform::server_no(&who)?, "argument `who` of raft.node.change")?;
    rt::guard(crate::raft::server::leads(m.world.here.clone()), "NotLeader")?;
    let tmp1 = m.world.me;
    let turn: crate::raft::server::Turn = crate::raft::server::change(
        tmp1,
        m.world.here.clone(),
        who,
    )?;
    if turn.now == m.world.here {
        return Err(rt::fail("TooSoon", vec![]));
    }
    done(m, turn.clone())?;
    Ok(())
}

/// what this server is, for whoever looks on: its role, its term, how much is committed, and its log
///
/// Rule `raft.node.show`, `raft/node.slg:71`.
///
/// One atomic step: nothing can end it after its first write.
pub fn show(m: &mut Machine) -> R<()> {
    let tmp1 = m.world.here.role.clone();
    let role: String = match &tmp1 {
        crate::raft::model::Role::Follower => String::from("follower"),
        crate::raft::model::Role::Candidate { .. } => String::from("candidate"),
        crate::raft::model::Role::Leader { .. } => String::from("leader"),
    };
    let log: String = rt::list::map(
            &m.world.here.kept.log,
            |e: crate::raft::model::Entry| -> R<String> {
                Ok(format!(" {}", crate::raft::wire::entry(e.clone())?))
            },
        )?
        .join(String::from("").as_str());
    let tmp2 = m.world.here.kept.term.show();
    let tmp3 = format!("{} {} {}{}", role, tmp2, m.world.here.commit.show(), log);
    crate::machine::out_line(m, tmp3)?;
    Ok(())
}
