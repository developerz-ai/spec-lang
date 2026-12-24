//! Module `errors`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{Int, R};
use std::collections::BTreeSet;

/// a denied call and a missing row look the same from outside; any other refusal is about the state that it found
///
/// Fn `errors.status_of`, `errors/contract.slg:4`.
pub fn status_of(sites: &BTreeSet<String>) -> R<Int> {
    Ok(if sites.contains("access") { 404 } else { 409 })
}
