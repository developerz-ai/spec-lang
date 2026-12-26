//! What a printed crate asks clippy and rustc about itself. That something in a program is always so, said twice or to
//! nobody's use, `spec-lang` tells its author, at the author's own line; so a printed gate asks how the program was
//! printed, and of the runtimes it asks everything.

/// The first lines of `src/lib.rs`: what is off, and why. Off is what a program can cause that `spec-lang test` takes;
/// what only the printer can cause stays on, among it `unused_must_use`, `unused_mut`, `unused_imports`,
/// `unused_braces` and `unreachable_patterns`.
pub const OFF: &str = r#"
#![allow(
    clippy::complexity,
    clippy::style,
    clippy::approx_constant,
    clippy::manual_unwrap_or_default,
    clippy::map_entry,
    clippy::vec_init_then_push,
    reason = "a program says a thing in its own way"
)]
#![allow(clippy::useless_vec, reason = "a list that waits until the arguments behind it are there is a `Vec`")]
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
#![allow(unused_assignments, unused_variables, reason = "a program may work out what it does not read")]
#![allow(
    clippy::doc_suspicious_footnotes,
    confusable_idents,
    mixed_script_confusables,
    nonstandard_style,
    uncommon_codepoints,
    reason = "the names and the comments are the program's"
)]
#![allow(clippy::large_enum_variant, reason = "how much a value holds is the program's")]
"#;

/// Before a module that no program is printed into: nothing is off there.
pub const ALL: &str = "#[warn(clippy::all, nonstandard_style, unconditional_recursion, unreachable_code, unused)]";
