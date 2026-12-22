//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, Opt, R};
use std::collections::{BTreeMap, BTreeSet};

/// Whether a value is of `ServerNo`.
pub fn server_no(v: &Int) -> R<bool> {
    range_1_5(v)
}

/// Whether a value is of `Value`.
pub fn value(v: &Int) -> R<bool> {
    range_0_9(v)
}

/// Whether a value is of `Pick`.
pub fn pick(v: &Int) -> R<bool> {
    range_0_99(v)
}

/// Whether a value is of `Index`.
pub fn index(v: &Int) -> R<bool> {
    int_where2(v)
}

/// Whether a value is of `Term`.
pub fn term(v: &Int) -> R<bool> {
    int_where1(v)
}

/// Whether a value is of `Map[ServerNo, Server]`.
pub fn map_server_no_server(v: &BTreeMap<Int, crate::raft::model::Server>) -> R<bool> {
    for x in v.keys() {
        if !server_no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Map[Term, Set[ServerNo]]`.
pub fn map_term_set_server_no(v: &BTreeMap<Int, BTreeSet<Int>>) -> R<bool> {
    for x in v.keys() {
        if !term(x)? {
            return Ok(false);
        }
    }
    for x in v.values() {
        if !set_server_no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Members`.
pub fn members(v: &BTreeSet<Int>) -> R<bool> {
    set_server_no_where3(v)
}

/// Whether a value is of `Arrivals`.
pub fn arrivals(v: &[Int]) -> R<bool> {
    list_pick_where0(v)
}

/// Whether a value is of `Option[ServerNo]`.
pub fn option_server_no(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !server_no(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Set[ServerNo]`.
pub fn set_server_no(v: &BTreeSet<Int>) -> R<bool> {
    for x in v {
        if !server_no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Map[ServerNo, Index]`.
pub fn map_server_no_index(v: &BTreeMap<Int, Int>) -> R<bool> {
    for x in v.keys() {
        if !server_no(x)? {
            return Ok(false);
        }
    }
    for x in v.values() {
        if !index(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Option[Index]`.
pub fn option_index(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !index(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `List[ServerNo]`.
pub fn list_server_no(v: &[Int]) -> R<bool> {
    for x in v {
        if !server_no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `List[Term]`.
pub fn list_term(v: &[Int]) -> R<bool> {
    for x in v {
        if !term(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `0..=60`.
pub fn range_0_60(v: &Int) -> R<bool> {
    Ok((0..=60).contains(v))
}

/// Whether a value is of `0..=3`.
pub fn range_0_3(v: &Int) -> R<bool> {
    Ok((0..=3).contains(v))
}

/// Whether a value is of `1..=5`.
pub fn range_1_5(v: &Int) -> R<bool> {
    Ok((1..=5).contains(v))
}

/// Whether a value is of `List[Pick] where self.size <= 3`.
pub fn list_pick_where0(v: &[Int]) -> R<bool> {
    if !list_pick(v)? {
        return Ok(false);
    }
    rt::holds(crate::raft::cluster::arrivals_holds(v.to_owned()))
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where1(v: &Int) -> R<bool> {
    rt::holds(crate::raft::model::term_holds(*v))
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where2(v: &Int) -> R<bool> {
    rt::holds(crate::raft::model::index_holds(*v))
}

/// Whether a value is of `0..=9`.
pub fn range_0_9(v: &Int) -> R<bool> {
    Ok((0..=9).contains(v))
}

/// Whether a value is of `0..=99`.
pub fn range_0_99(v: &Int) -> R<bool> {
    Ok((0..=99).contains(v))
}

/// Whether a value is of `List[Pick]`.
pub fn list_pick(v: &[Int]) -> R<bool> {
    for x in v {
        if !pick(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Set[ServerNo] where self.size > 0`.
pub fn set_server_no_where3(v: &BTreeSet<Int>) -> R<bool> {
    if !set_server_no(v)? {
        return Ok(false);
    }
    rt::holds(crate::raft::model::members_holds(v.to_owned()))
}
