//! What `spec-lang` does, whoever asks.
//!
//! A [`Project`] is a program on disk. Loaded, it is what every verb works on:
//! [`test`], [`prove`], [`view`], [`build`], [`bench`], [`diff`] with another program, [`land`] into one, [`story`] for
//! whoever does not read code, the [`edges`] of a rule, bodies to [`fill`] a hole, and [`batch`] for many programs at
//! once. A verb prints nothing and ends no process; its answer turns into a [`Reply`], which has one form whatever the
//! verb.

mod again;
pub mod ask;
pub mod batch;
pub mod bench;
pub mod build;
mod called;
pub mod checks;
pub mod diff;
pub mod doctor;
pub mod edges;
pub mod edit;
pub mod explain;
mod files;
pub mod fill;
pub mod fix;
mod gave;
mod git;
pub mod init;
pub mod land;
pub mod laws;
mod less;
mod listing;
mod members;
pub mod names;
mod numbers;
mod pin;
mod project;
pub mod prove;
pub mod reading;
pub mod repair;
mod reply;
pub mod retrace;
mod rows;
pub mod run;
pub mod session;
pub mod story;
pub mod test;
pub mod view;
mod whole;

pub use project::{Loaded, Overlay, Project, Stage, Stopped};
pub use reply::{Diagnostics, Reply};
