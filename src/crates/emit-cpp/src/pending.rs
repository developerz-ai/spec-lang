//! What a program may hold that this printer does not print in C++.
//! A form leaves the list with the code that prints it.

use spec_lang_lir::pending::*;

pub const PENDING: &[Form] = &[
    unrounded,
    shifts,
    splits,
    clamps,
    rates,
    data,
    casts,
    steps,
    engine,
    liveness,
    conversions,
    passes,
    data_field,
    step_time,
    places,
    notes,
    labels,
    replays,
    budgets,
    contracts,
    kernel,
    machine_bodies,
    devices,
    replicated,
    given_places,
    given_calls,
    laws,
    operations,
    note_values,
];
