//! What a program may hold that this printer does not print in C++.
//! A form leaves the list with the code that prints it.

use spec_lang_lir::pending::*;

pub const PENDING: &[Form] = &[
    budgets,
    contracts,
    conversions,
    data,
    data_field,
    devices,
    given_calls,
    given_joins,
    given_places,
    law_starts,
    liveness,
    machine_bodies,
    map_entries,
    note_values,
    notes,
    operations,
    pairs,
    passes,
    places,
    planned_faults,
    replicated,
];
