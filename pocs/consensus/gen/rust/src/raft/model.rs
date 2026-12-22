//! Module `raft.model`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::{BTreeMap, BTreeSet};

/// Type `raft.model.ServerNo`, `raft/model.slg:5`.
/// Checked against `1..=5` wherever a value of it is given.
pub type ServerNo = Int;

/// time is divided into terms, numbered by consecutive integers; each begins with an election (§5.1)
///
/// Type `raft.model.Term`, `raft/model.slg:7`.
/// Checked against `Int where self >= 0` wherever a value of it is given.
pub type Term = Int;

/// Type `raft.model.Index`, `raft/model.slg:10`.
/// Checked against `Int where self >= 0` wherever a value of it is given.
pub type Index = Int;

/// Type `raft.model.Value`, `raft/model.slg:11`.
/// Checked against `0..=9` wherever a value of it is given.
pub type Value = Int;

/// the servers that count; somebody always does
///
/// Type `raft.model.Members`, `raft/model.slg:13`.
/// Checked against `Set[ServerNo] where self.size > 0` wherever a value of it is given.
pub type Members = BTreeSet<Int>;

/// a cluster's configuration is an entry of the log like any other (D§4.1)
///
/// Sum `raft.model.What`, `raft/model.slg:16`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Put { value: Int },
    Cluster { of: BTreeSet<Int> },
}

impl Show for What {
    fn show(&self) -> String {
        match self {
            What::Put { value } => rt::show::record("Put", &[("value", value.show())]),
            What::Cluster { of } => rt::show::record("Cluster", &[("of", of.show())]),
        }
    }
}

impl What {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_put(value: Int) -> R<Self> {
        rt::claim(crate::conform::value(&value)?, "field `value`")?;
        Ok(What::Put { value })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_cluster(of: BTreeSet<Int>) -> R<Self> {
        rt::claim(crate::conform::members(&of)?, "field `of`")?;
        Ok(What::Cluster { of })
    }
}

/// Record `raft.model.Entry`, `raft/model.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub term: Int,
    pub what: What,
}

impl Show for Entry {
    fn show(&self) -> String {
        rt::show::record(
            "Entry",
            &[("term", self.term.show()), ("what", self.what.show())],
        )
    }
}

impl Entry {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(term: Int, what: What) -> R<Self> {
        rt::claim(crate::conform::term(&term)?, "field `term`")?;
        Ok(Entry { term, what })
    }
}

/// Record `raft.model.Place`, `raft/model.slg:21`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub term: Int,
    pub index: Int,
}

impl Show for Place {
    fn show(&self) -> String {
        rt::show::record(
            "Place",
            &[("term", self.term.show()), ("index", self.index.show())],
        )
    }
}

impl Place {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(term: Int, index: Int) -> R<Self> {
        rt::claim(crate::conform::term(&term)?, "field `term`")?;
        rt::claim(crate::conform::index(&index)?, "field `index`")?;
        Ok(Place { term, index })
    }
}

/// what is on stable storage before a server answers anybody (figure 2, persistent state)
///
/// Record `raft.model.Kept`, `raft/model.slg:23`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kept {
    pub term: Int,
    pub vote: Opt<Int>,
    pub log: Vec<Entry>,
}

impl Show for Kept {
    fn show(&self) -> String {
        rt::show::record(
            "Kept",
            &[
                ("term", self.term.show()),
                ("vote", self.vote.show()),
                ("log", self.log.show()),
            ],
        )
    }
}

impl Kept {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(term: Option<Int>, vote: Option<Opt<Int>>, log: Vec<Entry>) -> R<Self> {
        let term = term.unwrap_or_default();
        rt::claim(crate::conform::term(&term)?, "field `term`")?;
        let vote = vote.unwrap_or_default();
        rt::claim(crate::conform::option_server_no(&vote)?, "field `vote`")?;
        Ok(Kept { term, vote, log })
    }
}

/// Sum `raft.model.Role`, `raft/model.slg:26`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Follower,
    Candidate { votes: BTreeSet<Int> },
    Leader { next: BTreeMap<Int, Int>, held: BTreeMap<Int, Int> },
}

impl Show for Role {
    fn show(&self) -> String {
        match self {
            Role::Follower => "Follower".to_string(),
            Role::Candidate { votes } => {
                rt::show::record("Candidate", &[("votes", votes.show())])
            }
            Role::Leader { next, held } => {
                rt::show::record(
                    "Leader",
                    &[("next", next.show()), ("held", held.show())],
                )
            }
        }
    }
}

impl Role {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_candidate(votes: BTreeSet<Int>) -> R<Self> {
        rt::claim(crate::conform::set_server_no(&votes)?, "field `votes`")?;
        Ok(Role::Candidate { votes })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_leader(next: BTreeMap<Int, Int>, held: BTreeMap<Int, Int>) -> R<Self> {
        rt::claim(crate::conform::map_server_no_index(&next)?, "field `next`")?;
        rt::claim(crate::conform::map_server_no_index(&held)?, "field `held`")?;
        Ok(Role::Leader { next, held })
    }
}

/// all but `kept` is gone when a server stops (figure 2, volatile state)
///
/// Record `raft.model.Server`, `raft/model.slg:31`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Server {
    pub kept: Kept,
    pub role: Role,
    pub commit: Int,
}

impl Show for Server {
    fn show(&self) -> String {
        rt::show::record(
            "Server",
            &[
                ("kept", self.kept.show()),
                ("role", self.role.show()),
                ("commit", self.commit.show()),
            ],
        )
    }
}

impl Server {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(kept: Kept, role: Option<Role>, commit: Option<Int>) -> R<Self> {
        let role = match role {
            Some(v) => v,
            None => Role::Follower,
        };
        let commit = commit.unwrap_or_default();
        rt::claim(crate::conform::index(&commit)?, "field `commit`")?;
        Ok(Server { kept, role, commit })
    }
}

/// the two calls of §5.1 and their answers; an answer to `Append` says how far the log is now known to agree
///
/// Sum `raft.model.Says`, `raft/model.slg:34`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Says {
    AskVote { last: Place },
    Vote { yes: bool },
    Append { after: Place, entries: Vec<Entry>, commit: Int },
    Appended { upto: Opt<Int> },
}

impl Show for Says {
    fn show(&self) -> String {
        match self {
            Says::AskVote { last } => {
                rt::show::record("AskVote", &[("last", last.show())])
            }
            Says::Vote { yes } => rt::show::record("Vote", &[("yes", yes.show())]),
            Says::Append { after, entries, commit } => {
                rt::show::record(
                    "Append",
                    &[
                        ("after", after.show()),
                        ("entries", entries.show()),
                        ("commit", commit.show()),
                    ],
                )
            }
            Says::Appended { upto } => {
                rt::show::record("Appended", &[("upto", upto.show())])
            }
        }
    }
}

impl Says {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_append(after: Place, entries: Vec<Entry>, commit: Int) -> R<Self> {
        rt::claim(crate::conform::index(&commit)?, "field `commit`")?;
        Ok(Says::Append {
            after,
            entries,
            commit,
        })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_appended(upto: Opt<Int>) -> R<Self> {
        rt::claim(crate::conform::option_index(&upto)?, "field `upto`")?;
        Ok(Says::Appended { upto })
    }
}

/// Record `raft.model.Message`, `raft/model.slg:41`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Message {
    pub from: Int,
    pub to: Int,
    pub term: Int,
    pub says: Says,
}

impl Show for Message {
    fn show(&self) -> String {
        rt::show::record(
            "Message",
            &[
                ("from", self.from.show()),
                ("to", self.to.show()),
                ("term", self.term.show()),
                ("says", self.says.show()),
            ],
        )
    }
}

impl Message {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(from: Int, to: Int, term: Int, says: Says) -> R<Self> {
        rt::claim(crate::conform::server_no(&from)?, "field `from`")?;
        rt::claim(crate::conform::server_no(&to)?, "field `to`")?;
        rt::claim(crate::conform::term(&term)?, "field `term`")?;
        Ok(Message { from, to, term, says })
    }
}

/// The claim `self >= 0`.
pub fn term_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// The claim `self >= 0`.
pub fn index_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// The claim `self.size > 0`.
pub fn members_holds(self_: BTreeSet<Int>) -> R<bool> {
    Ok(rt::int::count(self_.len()) > 0)
}

/// Fn `raft.model.end`, `raft/model.slg:43`.
pub fn end(log: Vec<Entry>) -> R<Place> {
    Place::new(rt::list::last(&log)?.term, rt::int::sub(rt::int::count(log.len()), 1)?)
}

/// of two logs the one with the later last term is more up to date; with the same last term, the longer one (§5.4.1)
///
/// Fn `raft.model.up_to_date`, `raft/model.slg:45`.
pub fn up_to_date(theirs: Place, mine: Place) -> R<bool> {
    Ok(
        (theirs.term > mine.term)
            || ((theirs.term == mine.term) && (theirs.index >= mine.index)),
    )
}

/// two logs that agree on one entry agree on all before it, so this is all a follower asks (§5.3)
///
/// Fn `raft.model.agrees`, `raft/model.slg:55`.
pub fn agrees(log: Vec<Entry>, at: Place) -> R<bool> {
    let tmp1 = rt::list::get(&log, at.index);
    Ok(
        match &tmp1 {
            Opt::Some(tmp2) => {
                let e = (*tmp2).clone();
                e.term == at.term
            }
            Opt::None => false,
        },
    )
}

/// the latest configuration in the log counts, committed or not (D§4.1)
///
/// Fn `raft.model.members`, `raft/model.slg:61`.
pub fn members(log: Vec<Entry>) -> R<BTreeSet<Int>> {
    let result: BTreeSet<Int> = {
        let mut latest: BTreeSet<Int> = BTreeSet::<Int>::new();
        rt::claim(crate::conform::set_server_no(&latest)?, "`latest`")?;
        for e in log.clone() {
            match &e.what {
                What::Cluster { of: tmp1, .. } => {
                    let of = (*tmp1).clone();
                    {
                        let tmp2 = of.clone();
                        rt::claim(
                            crate::conform::set_server_no(&tmp2)?,
                            "a write to latest",
                        )?;
                        latest = tmp2;
                    }
                }
                What::Put { .. } => {}
            };
        }
        latest.clone()
    };
    rt::claim(
        crate::conform::set_server_no(&result)?,
        "the result of raft.model.members",
    )?;
    Ok(result)
}

/// any two majorities of one configuration share a server
///
/// Fn `raft.model.majority`, `raft/model.slg:73`.
pub fn majority(of: BTreeSet<Int>, yes: BTreeSet<Int>) -> R<bool> {
    rt::claim(
        crate::conform::set_server_no(&of)?,
        "argument `of` of raft.model.majority",
    )?;
    rt::claim(
        crate::conform::set_server_no(&yes)?,
        "argument `yes` of raft.model.majority",
    )?;
    Ok(
        rt::int::mul(
            rt::int::count(
                rt::list::filter(
                        &of.iter().cloned().collect::<Vec<_>>(),
                        |it: Int| -> R<bool> { Ok(yes.contains(&it)) },
                    )?
                    .iter()
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    .len(),
            ),
            2,
        )? > rt::int::count(of.len()),
    )
}
