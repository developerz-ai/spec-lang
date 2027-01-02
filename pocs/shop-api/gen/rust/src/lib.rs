//! A spec-lang program printed as Rust by spec-lang's Rust printer: its modules, its world and machine, its checks.

#![allow(
    clippy::complexity,
    clippy::style,
    clippy::approx_constant,
    clippy::manual_unwrap_or_default,
    clippy::map_entry,
    clippy::vec_init_then_push,
    reason = "a program says a thing in its own way"
)]
#![allow(
    clippy::useless_vec,
    reason = "a list that waits until the arguments behind it are there is a `Vec`"
)]
#![allow(
    clippy::absurd_extreme_comparisons,
    clippy::almost_swapped,
    clippy::bad_bit_mask,
    clippy::eq_op,
    clippy::erasing_op,
    clippy::ifs_same_cond,
    clippy::impossible_comparisons,
    clippy::min_max,
    clippy::modulo_one,
    clippy::never_loop,
    clippy::overly_complex_bool_expr,
    clippy::redundant_comparisons,
    clippy::reversed_empty_ranges,
    clippy::self_assignment,
    clippy::unit_cmp,
    clippy::while_immutable_condition,
    unconditional_recursion,
    unreachable_code,
    unused_comparisons,
    reason = "a program may ask what is always so, and turn a loop once or for ever"
)]
#![allow(
    unused_assignments,
    unused_variables,
    reason = "a program may work out what it does not read"
)]
#![allow(
    clippy::doc_suspicious_footnotes,
    confusable_idents,
    mixed_script_confusables,
    nonstandard_style,
    uncommon_codepoints,
    reason = "the names and the comments are the program's"
)]
#![allow(clippy::large_enum_variant, reason = "how much a value holds is the program's")]
pub mod checks;
pub mod conform;
pub mod draw;

#[warn(
    clippy::all,
    nonstandard_style,
    unconditional_recursion,
    unreachable_code,
    unused
)]
pub mod libs;
pub mod machine;
pub mod manifest;
pub mod patterns;
pub mod seen;
pub mod units;
pub mod waits;
pub mod apps;
pub mod errors;
pub mod http;
pub mod kernel;
pub mod shop;
pub mod web;

#[warn(
    clippy::all,
    nonstandard_style,
    unconditional_recursion,
    unreachable_code,
    unused
)]
pub mod rt;
