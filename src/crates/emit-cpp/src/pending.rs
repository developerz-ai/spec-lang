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
    large_arrays,
    law_starts,
    ledgers,
    liveness,
    note_values,
    notes,
    operations,
    passes,
    places,
    planned_faults,
    replicated,
];
