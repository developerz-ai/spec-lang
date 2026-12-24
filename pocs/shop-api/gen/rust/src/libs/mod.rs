//! The runtimes of the libraries the app uses, copied from `libs/<name>/real/rust/`.

pub mod http;
pub mod cli;

/// What of `cli` only an app has in which something waits.
#[path = "cli/waits/mod.rs"]
pub mod cli_waits;
