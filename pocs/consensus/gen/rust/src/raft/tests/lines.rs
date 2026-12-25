//! Module `raft.tests.lines`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, R};
use crate::machine::Machine;

/// Test `raft.tests.lines.a_server_leads_and_agrees`, `raft/tests/lines.slg:5`.
pub fn a_server_leads_and_agrees(m: &mut Machine) -> R<()> {
    crate::raft::node::start(m, 2)?;
    let tmp1 = rt::settle(crate::raft::node::ask(m, 7))?;
    rt::expect_fail(tmp1, "NotLeader", vec![])?;
    crate::raft::node::time_out(m)?;
    rt::assert(crate::machine::out_text(m)? == "2 1 1 ask 0 0\n2 3 1 ask 0 0\n")?;
    crate::raft::node::hear(m, "3 2 1 yes")?;
    crate::raft::node::ask(m, 7)?;
    crate::raft::node::hear(m, "3 2 1 upto 1")?;
    crate::raft::node::show(m)?;
    rt::assert(crate::machine::out_text(m)?.contains("leader 1 1 0=1,2,3 1:7\n"))?;
    Ok(())
}

/// Test `raft.tests.lines.it_changes_the_cluster_once_at_a_time`, `raft/tests/lines.slg:17`.
pub fn it_changes_the_cluster_once_at_a_time(m: &mut Machine) -> R<()> {
    crate::raft::node::change(m, 4)?;
    let tmp1 = rt::settle(crate::raft::node::change(m, 5))?;
    rt::expect_fail(tmp1, "TooSoon", vec![])?;
    crate::raft::node::show(m)?;
    rt::assert(
        crate::machine::out_text(m)?.contains("2 4 1 append 0 0 1 1:7 1=1,2,3,4\n"),
    )?;
    rt::assert(
        crate::machine::out_text(m)?.contains("leader 1 1 0=1,2,3 1:7 1=1,2,3,4\n"),
    )?;
    Ok(())
}

/// Test `raft.tests.lines.it_tells_the_others_that_it_leads`, `raft/tests/lines.slg:26`.
pub fn it_tells_the_others_that_it_leads(m: &mut Machine) -> R<()> {
    crate::raft::node::beat(m)?;
    rt::assert(
        crate::machine::out_text(m)? == "2 1 1 append 0 0 1 1:7\n2 3 1 append 1 1 1\n",
    )?;
    Ok(())
}

/// Test `raft.tests.lines.a_server_that_stands_for_election_changes_nothing`, `raft/tests/lines.slg:32`.
pub fn a_server_that_stands_for_election_changes_nothing(m: &mut Machine) -> R<()> {
    crate::raft::node::start(m, 2)?;
    crate::raft::node::time_out(m)?;
    let tmp1 = rt::settle(crate::raft::node::change(m, 4))?;
    rt::expect_fail(tmp1, "NotLeader", vec![])?;
    crate::raft::node::show(m)?;
    rt::assert(crate::machine::out_text(m)?.contains("candidate 1 0 0=1,2,3\n"))?;
    Ok(())
}

/// what it knows of the others and of what is committed is gone; its term, its vote and its log are not
///
/// Test `raft.tests.lines.it_comes_back_with_what_it_stored`, `raft/tests/lines.slg:40`.
pub fn it_comes_back_with_what_it_stored(m: &mut Machine) -> R<()> {
    crate::raft::node::start(m, 2)?;
    crate::raft::node::show(m)?;
    crate::raft::node::beat(m)?;
    crate::raft::node::hear(m, "1 2 1 ask 1 1")?;
    rt::assert(crate::machine::out_text(m)? == "follower 1 0 0=1,2,3 1:7\n2 1 1 no\n")?;
    Ok(())
}

/// Test `raft.tests.lines.only_a_message_to_it_is_heard`, `raft/tests/lines.slg:50`.
pub fn only_a_message_to_it_is_heard(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(crate::raft::node::hear(m, "3 1 1 upto 1"))?;
    rt::expect_fail(tmp1, "NotForMe", vec![])?;
    let tmp2 = rt::settle(crate::raft::node::hear(m, "hello"))?;
    rt::expect_fail(tmp2, "NotForMe", vec![])?;
    rt::assert(crate::machine::out_text(m)?.is_empty())?;
    Ok(())
}
