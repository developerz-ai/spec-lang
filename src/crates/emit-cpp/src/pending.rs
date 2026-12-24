//! What a program may hold that this printer does not print in C++.
//! A form leaves the list with the code that prints it.

use spec_lang_lir::pending::*;

/// One name a line, also where they would fit on one: teams that each print another form do not meet there.
#[rustfmt::skip]
pub const PENDING: &[Form] = &[
    budgets,
    conversions,
    data,
    data_field,
    devices,
    large_arrays,
    note_values,
    notes,
    operations,
    passes,
    places,
    replicated,
];
