//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::rt::program::What;
use crate::machine::{Event, World};
use std::collections::{BTreeMap, BTreeSet};

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Message`
    pub message: Vec<crate::raft::model::Message>,
    /// `0..=60`
    pub range_0_60: Vec<Int>,
    /// `0..=3`
    pub range_0_3: Vec<Int>,
    /// `Text`
    pub text: Vec<String>,
    /// `World`
    pub world: Vec<crate::raft::cluster::World>,
    /// `ServerNo`
    pub server_no: Vec<Int>,
    /// `Server`
    pub server: Vec<crate::raft::model::Server>,
    /// `Move`
    pub r#move: Vec<crate::raft::cluster::Move>,
    /// `Arrivals`
    pub arrivals: Vec<Vec<Int>>,
    /// `Term`
    pub term: Vec<Int>,
    /// `Says`
    pub says: Vec<crate::raft::model::Says>,
    /// `1..=5`
    pub range_1_5: Vec<Int>,
    /// `Kept`
    pub kept: Vec<crate::raft::model::Kept>,
    /// `Role`
    pub role: Vec<crate::raft::model::Role>,
    /// `Index`
    pub index: Vec<Int>,
    /// `Value`
    pub value: Vec<Int>,
    /// `Pick`
    pub pick: Vec<Int>,
    /// `List[Pick] where self.size <= 3`
    pub list_pick_where0: Vec<Vec<Int>>,
    /// `Step`
    pub step: Vec<crate::raft::tests::middle::Step>,
    /// `Int where self >= 0`
    pub int_where1: Vec<Int>,
    /// `Place`
    pub place: Vec<crate::raft::model::Place>,
    /// `Applied`
    pub applied: Vec<crate::raft::cluster::Applied>,
    /// `Int where self >= 0`
    pub int_where2: Vec<Int>,
    /// `0..=9`
    pub range_0_9: Vec<Int>,
    /// `0..=99`
    pub range_0_99: Vec<Int>,
    /// `Int`
    pub int: Vec<Int>,
    /// `Entry`
    pub entry: Vec<crate::raft::model::Entry>,
    /// `What`
    pub what: Vec<crate::raft::model::What>,
    /// `Members`
    pub members: Vec<BTreeSet<Int>>,
    /// `Set[ServerNo] where self.size > 0`
    pub set_server_no_where3: Vec<BTreeSet<Int>>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_world(&world.world, seen);
    see_text(&world.seen, seen);
    see_server_no(&world.me, seen);
    see_server(&world.here, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    if let Event::Happens { what: x0, arrivals: x1 } = event {
        see_move(x0, seen);
        see_arrivals(x1, seen);
    }
}

/// Every value the constants of `raft.cluster.every_world_was_come_to` hold.
pub fn law_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// Every value the constants of `raft.laws.election_safety` hold.
pub fn law_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// Every value the constants of `raft.laws.leader_append_only` hold.
pub fn law_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// Every value the constants of `raft.laws.log_matching` hold.
pub fn law_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// Every value the constants of `raft.laws.leader_completeness` hold.
pub fn law_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// Every value the constants of `raft.laws.state_machine_safety` hold.
pub fn law_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::raft::cluster::start()?.to_owned();
    see_world(&c0, seen);
    let c1 = crate::raft::server::founders()?.to_owned();
    see_members(&c1, seen);
    Ok(())
}

/// A value of `World`, and what it holds.
fn see_world(v: &crate::raft::cluster::World, seen: &mut Seen<Typed>) {
    seen.of.world.push(v.to_owned());
    see_map_server_no_server(&v.servers, seen);
    see_list_message(&v.net, seen);
    see_map_term_set_server_no(&v.elected, seen);
    see_set_applied(&v.applied, seen);
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `ServerNo`, and what it holds.
fn see_server_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.server_no.push(*v);
    see_range_1_5(v, seen);
}

/// A value of `Server`, and what it holds.
fn see_server(v: &crate::raft::model::Server, seen: &mut Seen<Typed>) {
    seen.of.server.push(v.to_owned());
    see_kept(&v.kept, seen);
    see_role(&v.role, seen);
    see_index(&v.commit, seen);
}

/// A value of `Move`, and what it holds.
fn see_move(v: &crate::raft::cluster::Move, seen: &mut Seen<Typed>) {
    seen.of.r#move.push(v.to_owned());
    match v {
        crate::raft::cluster::Move::TimeOut { no: x0 } => {
            see_server_no(x0, seen);
        }
        crate::raft::cluster::Move::Ask { at: x0, value: x1 } => {
            see_server_no(x0, seen);
            see_value(x1, seen);
        }
        crate::raft::cluster::Move::Change { at: x0, who: x1 } => {
            see_server_no(x0, seen);
            see_server_no(x1, seen);
        }
        crate::raft::cluster::Move::Beat { at: x0 } => {
            see_server_no(x0, seen);
        }
        crate::raft::cluster::Move::Deliver { n: x0, .. } => {
            see_pick(x0, seen);
        }
        crate::raft::cluster::Move::Lose { n: x0 } => {
            see_pick(x0, seen);
        }
        crate::raft::cluster::Move::Restart { no: x0 } => {
            see_server_no(x0, seen);
        }
    }
}

/// A value of `Arrivals`, and what it holds.
fn see_arrivals(v: &[Int], seen: &mut Seen<Typed>) {
    seen.of.arrivals.push(v.to_owned());
    see_list_pick_where0(v, seen);
}

/// A value of `Members`, and what it holds.
fn see_members(v: &BTreeSet<Int>, seen: &mut Seen<Typed>) {
    seen.of.members.push(v.to_owned());
    see_set_server_no_where3(v, seen);
}

/// A value of `Map[ServerNo, Server]`, and what it holds.
fn see_map_server_no_server(
    v: &BTreeMap<Int, crate::raft::model::Server>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_server_no(k, seen);
        see_server(x, seen);
    }
}

/// A value of `List[Message]`, and what it holds.
fn see_list_message(v: &[crate::raft::model::Message], seen: &mut Seen<Typed>) {
    for x in v {
        see_message(x, seen);
    }
}

/// A value of `Map[Term, Set[ServerNo]]`, and what it holds.
fn see_map_term_set_server_no(v: &BTreeMap<Int, BTreeSet<Int>>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_term(k, seen);
        see_set_server_no(x, seen);
    }
}

/// A value of `Set[Applied]`, and what it holds.
fn see_set_applied(v: &BTreeSet<crate::raft::cluster::Applied>, seen: &mut Seen<Typed>) {
    for x in v {
        see_applied(x, seen);
    }
}

/// A value of `1..=5`, and what it holds.
fn see_range_1_5(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_5.push(*v);
    seen.ints.push(*v);
}

/// A value of `Kept`, and what it holds.
fn see_kept(v: &crate::raft::model::Kept, seen: &mut Seen<Typed>) {
    seen.of.kept.push(v.to_owned());
    see_term(&v.term, seen);
    see_option_server_no(&v.vote, seen);
    see_list_entry(&v.log, seen);
}

/// A value of `Role`, and what it holds.
fn see_role(v: &crate::raft::model::Role, seen: &mut Seen<Typed>) {
    seen.of.role.push(v.to_owned());
    match v {
        crate::raft::model::Role::Candidate { votes: x0 } => {
            see_set_server_no(x0, seen);
        }
        crate::raft::model::Role::Leader { next: x0, held: x1 } => {
            see_map_server_no_index(x0, seen);
            see_map_server_no_index(x1, seen);
        }
        _ => {}
    }
}

/// A value of `Index`, and what it holds.
fn see_index(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.index.push(*v);
    see_int_where2(v, seen);
}

/// A value of `Value`, and what it holds.
fn see_value(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.value.push(*v);
    see_range_0_9(v, seen);
}

/// A value of `Pick`, and what it holds.
fn see_pick(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.pick.push(*v);
    see_range_0_99(v, seen);
}

/// A value of `List[Pick] where self.size <= 3`, and what it holds.
fn see_list_pick_where0(v: &[Int], seen: &mut Seen<Typed>) {
    seen.of.list_pick_where0.push(v.to_owned());
    see_list_pick(v, seen);
}

/// A value of `Set[ServerNo] where self.size > 0`, and what it holds.
fn see_set_server_no_where3(v: &BTreeSet<Int>, seen: &mut Seen<Typed>) {
    seen.of.set_server_no_where3.push(v.to_owned());
    see_set_server_no(v, seen);
}

/// A value of `Message`, and what it holds.
fn see_message(v: &crate::raft::model::Message, seen: &mut Seen<Typed>) {
    seen.of.message.push(v.to_owned());
    see_server_no(&v.from, seen);
    see_server_no(&v.to, seen);
    see_term(&v.term, seen);
    see_says(&v.says, seen);
}

/// A value of `Term`, and what it holds.
fn see_term(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.term.push(*v);
    see_int_where1(v, seen);
}

/// A value of `Set[ServerNo]`, and what it holds.
fn see_set_server_no(v: &BTreeSet<Int>, seen: &mut Seen<Typed>) {
    for x in v {
        see_server_no(x, seen);
    }
}

/// A value of `Applied`, and what it holds.
fn see_applied(v: &crate::raft::cluster::Applied, seen: &mut Seen<Typed>) {
    seen.of.applied.push(v.to_owned());
    see_index(&v.index, seen);
    see_entry(&v.entry, seen);
    see_term(&v.r#in, seen);
}

/// A value of `Option[ServerNo]`, and what it holds.
fn see_option_server_no(v: &Opt<Int>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_server_no(x, seen);
    }
}

/// A value of `List[Entry]`, and what it holds.
fn see_list_entry(v: &[crate::raft::model::Entry], seen: &mut Seen<Typed>) {
    for x in v {
        see_entry(x, seen);
    }
}

/// A value of `Map[ServerNo, Index]`, and what it holds.
fn see_map_server_no_index(v: &BTreeMap<Int, Int>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_server_no(k, seen);
        see_index(x, seen);
    }
}

/// A value of `Int where self >= 0`, and what it holds.
fn see_int_where2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where2.push(*v);
    see_int(v, seen);
}

/// A value of `0..=9`, and what it holds.
fn see_range_0_9(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_9.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=99`, and what it holds.
fn see_range_0_99(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_99.push(*v);
    seen.ints.push(*v);
}

/// A value of `List[Pick]`, and what it holds.
fn see_list_pick(v: &[Int], seen: &mut Seen<Typed>) {
    for x in v {
        see_pick(x, seen);
    }
}

/// A value of `Says`, and what it holds.
fn see_says(v: &crate::raft::model::Says, seen: &mut Seen<Typed>) {
    seen.of.says.push(v.to_owned());
    match v {
        crate::raft::model::Says::AskVote { last: x0 } => {
            see_place(x0, seen);
        }
        crate::raft::model::Says::Append { after: x0, entries: x1, commit: x2 } => {
            see_place(x0, seen);
            see_list_entry(x1, seen);
            see_index(x2, seen);
        }
        crate::raft::model::Says::Appended { upto: x0 } => {
            see_option_index(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Int where self >= 0`, and what it holds.
fn see_int_where1(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where1.push(*v);
    see_int(v, seen);
}

/// A value of `Entry`, and what it holds.
fn see_entry(v: &crate::raft::model::Entry, seen: &mut Seen<Typed>) {
    seen.of.entry.push(v.to_owned());
    see_term(&v.term, seen);
    see_what(&v.what, seen);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}

/// A value of `Place`, and what it holds.
fn see_place(v: &crate::raft::model::Place, seen: &mut Seen<Typed>) {
    seen.of.place.push(v.to_owned());
    see_term(&v.term, seen);
    see_index(&v.index, seen);
}

/// A value of `Option[Index]`, and what it holds.
fn see_option_index(v: &Opt<Int>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_index(x, seen);
    }
}

/// A value of `What`, and what it holds.
fn see_what(v: &crate::raft::model::What, seen: &mut Seen<Typed>) {
    seen.of.what.push(v.to_owned());
    match v {
        crate::raft::model::What::Put { value: x0 } => {
            see_value(x0, seen);
        }
        crate::raft::model::What::Cluster { of: x0 } => {
            see_members(x0, seen);
        }
    }
}
