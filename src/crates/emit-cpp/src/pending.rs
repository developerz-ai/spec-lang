//! What a program may hold that this printer does not print in C++.
//! A form leaves the list with the code that prints it.

use spec_lang_lir::pending::*;

pub const PENDING: &[Form] = &[
    data,
    liveness,
    conversions,
    passes,
    data_field,
    map_entries,
    places,
    notes,
    budgets,
    contracts,
    machine_bodies,
    devices,
    replicated,
    given_places,
    given_joins,
    given_calls,
    pairs,
    operations,
    note_values,
];
